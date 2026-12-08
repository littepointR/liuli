use crate::{
    bindings,
    emit::{Compiler, handlers},
    syntax::{Child, Dynamic, Node, Page, Slot},
};
use proc_macro2::TokenStream as Tokens;
use quote::quote;
use std::collections::BTreeSet;
use syn::{Error, Expr, Ident, Lit, Result};

/// Emit build and dispatch from a single walk, so hidden branches and repeated
/// business keys have the same identity in both. Actions never mount widgets.
#[derive(Default)]
struct Code {
    build: Tokens,
    actions: Tokens,
}

struct DynamicPage<'a> {
    nodes: Compiler<'a>,
    ordinal: u32,
    structural: BTreeSet<Ident>,
    reads_model: bool,
    fixed: bool,
    repeated: usize,
    row_site: Option<u32>,
    stride: Tokens,
}

fn call_args(expr: &mut Expr) -> Result<&mut syn::punctuated::Punctuated<Expr, syn::Token![,]>> {
    match expr {
        Expr::Call(call) => Ok(&mut call.args),
        Expr::MethodCall(call) => Ok(&mut call.args),
        _ => Err(Error::new_spanned(
            expr,
            "expected a modifier function or method call",
        )),
    }
}

pub fn page(p: &mut Page) -> Result<Tokens> {
    let core = &p.core;
    let scene_values = if p.scene {
        p.root.props.remove("values").map(|(_, v)| v)
    } else {
        None
    };
    let mut compiler = DynamicPage {
        nodes: Compiler::new(p),
        ordinal: 0,
        structural: BTreeSet::new(),
        reads_model: false,
        fixed: true,
        repeated: 0,
        row_site: None,
        stride: quote!(0u32),
    };
    compiler
        .nodes
        .indices
        .extend(["model", "ui", "theme", "values"].map(|s| syn::parse_str(s).unwrap()));
    compiler.nodes.runtime = true;
    let theme = p
        .theme
        .as_ref()
        .map(|expr| compiler.runtime(expr))
        .unwrap_or_else(|| syn::parse_quote!(()));
    let theme = borrow_theme(&theme);
    // A fixed declaration already handles theme projection, including computed themes.
    compiler.fixed = !compiler.reads_model && !p.root.props.contains_key("on_action");
    let fragment = p.scene && p.name == "fragment";
    let children = p.scene && p.name == "children";
    let Code { build, mut actions } = if fragment || children {
        compiler.children(&p.root.children)?
    } else {
        compiler.node(&p.root)?
    };
    let sites = compiler.ordinal;
    let theme_arg = Ident::new("theme", p.name.span());
    if (!p.scene || p.theme.is_some()) && bindings::local_reads(&actions)?.contains(&theme_arg) {
        actions = quote!(let #theme_arg = #theme; #actions);
    }
    if p.scene {
        let fallback = p
            .root
            .props
            .get("on_action")
            .map(|(_, f)| quote!((#f)(__liuli_event)));
        let has_actions = !actions.is_empty() || fallback.is_some();
        let fallback = fallback.unwrap_or(quote!(None));
        let decoder = quote!(move |__liuli_event: #core::input::UiAction| {
            const __LIULI_PAGE_SITES: u32 = #sites;
            #actions #fallback
        });
        let ui = Ident::new("ui", p.name.span());
        let passed = Ident::new("values", p.name.span());
        let model = Ident::new("model", p.name.span());
        let reader = p
            .inputs
            .as_ref()
            .filter(|_| !fragment && scene_values.is_none())
            .map(|group| quote!(let __liuli_read = |source| #group::read(#model, source);));
        let values = match (scene_values, fragment, &p.inputs) {
            (Some(v), _, _) => quote!(#v),
            (None, true, _) => quote!(#passed),
            (None, false, Some(group)) => {
                quote!(#core::output::OutputValues::in_page(&__liuli_read, #group::PAGE))
            }
            _ => quote!(#core::output::OutputValues::new(&|_| None)),
        };
        let theme = if fragment && p.theme.is_none() {
            quote!(__liuli_inherited)
        } else {
            theme
        };
        let expose_theme = (p.theme.is_some() || fragment)
            .then(|| quote!(#[allow(unused_variables)] let #theme_arg = __liuli_theme;));
        let body = quote! {
            const __LIULI_PAGE_SITES: u32 = #sites;
            let __liuli_theme = #theme;
            #expose_theme
            #reader
            #[allow(unused_variables)]
            let __liuli_values = #values;
            #build
            Ok::<(), #core::capacity::BuildError>(())
        };
        if fragment || children {
            if p.root.props.keys().any(|k| k != "on_action") {
                return Err(Error::new(
                    p.name.span(),
                    "a children block has no root to style",
                ));
            }
            let parent = p
                .root
                .key
                .as_ref()
                .ok_or_else(|| Error::new(p.name.span(), "expected children(parent)"))?;
            if fragment {
                let inherited = p.inherited_theme.as_ref().map(|ty| quote!(: &#ty));
                return Ok(quote!({
                    let __liuli_base = #parent;
                    #core::scene::fragment(move |#ui, __liuli_inherited #inherited, #passed| {
                        let __liuli_key = __liuli_base;
                        #body
                    }, #decoder)
                }));
            }
            let route = has_actions.then(|| quote!(.map(|()| #decoder)));
            return Ok(quote!((#parent).mount_with(|#ui| {
                let __liuli_key = #ui.container_key();
                #body
            })#route));
        }
        if has_actions {
            return Ok(quote!(#core::scene::routed_scene(move |__liuli_out| { #body }, #decoder)));
        }
        return Ok(quote!(#core::scene::from_builder(move |__liuli_out| { #body })));
    }
    if compiler.fixed {
        return crate::emit::page(p);
    }
    let mask = compiler.structure_mask()?;
    let name = &p.name;
    let attrs = &p.attrs;
    let read = p
        .inputs
        .as_ref()
        .map(|g| quote!(#g::read))
        .unwrap_or(quote!(|_, _| None));
    let scope = p
        .inputs
        .as_ref()
        .map(|g| quote!(#g::PAGE))
        .unwrap_or(quote!(0));
    let fallback = p
        .root
        .props
        .get("on_action")
        .map(|(_, f)| quote!((#f)(model, __liuli_event)))
        .unwrap_or(quote!(None));
    let model_arg = Ident::new("model", name.span());
    let theme_arg = Ident::new("theme", name.span());
    let values_arg = Ident::new("values", name.span());
    let export = match &p.vis {
        syn::Visibility::Public(_) => Some(quote!(#[macro_export])),
        _ => None,
    };
    let local_export = if let syn::Visibility::Restricted(vis) = &p.vis {
        let cfg = p.cfg();
        Some(quote!(#(#cfg)* #vis use #name;))
    } else {
        None
    };
    let body = |infer: bool| quote!({
        const __LIULI_INFER_BRANCHES: bool = #infer;
        let _ = (&model, &values);
        const __LIULI_PAGE_SITES: u32 = #sites;
        #[allow(unused_variables)]
        let (#model_arg, #values_arg) = (model, values);
        let __liuli_values = values;
        let __liuli_theme = #theme;
        #[allow(unused_variables)]
        let #theme_arg = __liuli_theme;
        #build
        Ok(())
    });
    let app = |state: Tokens, view: Tokens| {
        quote! {
            type ViewState = #state;
            const OUTPUT_VIEW: Option<#core::output::OutputView<Self::Model, Self::ViewState>> = Some(#view);
            fn on_action(model: &Self::Model, __liuli_event: #core::input::UiAction) -> Option<Self::Msg> {
                let _ = &model;
                #[allow(unused_variables)]
                let #model_arg = model;
                const __LIULI_PAGE_SITES: u32 = #sites;
                #actions
                #fallback
            }
        }
    };
    let inferred_body = body(true);
    let explicit_body = body(false);
    let inferred = quote!(|model, values, __liuli_out| #inferred_body);
    let explicit = quote!(|model, values, __liuli_out| #explicit_body);
    let automatic =
        app(quote!(()), quote!(#core::output::OutputView::dynamic_page(#scope, #mask, #read, #inferred)));
    let scoped = app(quote!((u8, <Self::Model as #core::output::PageSources>::Structure)),
        quote!(#core::output::OutputView::pages($reader, #explicit)));
    let borrowed = app(quote!(()), quote!(#core::output::OutputView::model($reader, #explicit)));
    Ok(quote! {
        #(#attrs)*
        #export
        #[allow(unused_macros)]
        macro_rules! #name {
            () => { #automatic };
            (model($reader:expr)) => { #borrowed };
            (pages($reader:expr)) => { #scoped };
            (scene($model:expr, $values:expr)) => {{
                let model = $model;
                let values = $values;
                #core::scene::from_builder(move |__liuli_out| #explicit_body)
            }};
        }
        #local_export
    })
}

// Borrow inside conditionals: never copy a large theme just to choose a preset.
fn borrow_theme(expr: &Expr) -> Tokens {
    match expr {
        Expr::If(e)
            if let Some((_, other)) = &e.else_branch
                && let [syn::Stmt::Expr(yes, None)] = e.then_branch.stmts.as_slice() =>
        {
            let cond = &e.cond;
            let yes = borrow_theme(yes);
            let no = borrow_theme(other);
            quote!(if #cond { #yes } else { #no })
        }
        Expr::Block(b) if let [syn::Stmt::Expr(e, None)] = b.block.stmts.as_slice() => {
            borrow_theme(e)
        }
        Expr::Match(m) => {
            let mut m = m.clone();
            for arm in &mut m.arms {
                *arm.body = syn::parse2(borrow_theme(&arm.body)).expect("borrow expression");
                arm.comma = Some(Default::default());
            }
            quote!(#m)
        }
        _ => quote!(&(#expr)),
    }
}

impl DynamicPage<'_> {
    fn structure_mask(&self) -> Result<Tokens> {
        if self.reads_model { return Ok(quote!(u32::MAX)); }
        let sources = self.structural.iter().map(|id| bindings::field(self.nodes.page, id))
            .collect::<Result<Vec<_>>>()?;
        Ok(quote!(0u32 #(| #sources.mask())*))
    }

    /// An unmounted branch has no structural readers. Record its mask at its
    /// actual mount site, so predicates and arbitrary Rust callbacks run once.
    fn branch_children(&mut self, children: &[Child]) -> Result<Code> {
        if self.nodes.page.scene { return self.children(children); }
        let outer_fields = core::mem::take(&mut self.structural);
        let outer_model = core::mem::take(&mut self.reads_model);
        let mut code = self.children(children)?;
        if self.reads_model || !self.structural.is_empty() {
            let ui = Ident::new("ui", self.nodes.page.name.span());
            let mask = self.structure_mask()?;
            let body = code.build;
            code.build = quote!(if __LIULI_INFER_BRANCHES { #ui.track_structure(#mask); } #body);
        }
        self.structural = outer_fields;
        self.reads_model = outer_model;
        Ok(code)
    }

    fn slot(&mut self, slot: Slot, ui: &Ident) -> Result<(Tokens, Tokens)> {
        let args = slot.args;
        let outer = self.nodes.indices.len();
        self.nodes.indices.extend(args.iter().cloned());
        let outer_row = self.row_site;
        if !args.is_empty() {
            self.repeated += 1;
            self.row_site = None;
        }
        let Code { build, actions } = self.branch_children(&slot.children)?;
        if !args.is_empty() {
            self.repeated -= 1;
            self.row_site = outer_row;
        }
        self.nodes.indices.truncate(outer);
        let actions = if !actions.is_empty() && !args.is_empty() {
            let lookup = slot.lookup.ok_or_else(|| Error::new(args[0].span(),
                "a slot with row handlers needs `|row| from lookup;` to decode its business key"))?;
            let lookup = self.decoder(&lookup);
            let pattern = if args.len() == 1 {
                quote!(#(#args)*)
            } else {
                quote!((#(#args),*))
            };
            quote!(if let Some(#pattern) = (#lookup)(__liuli_event.key) { #actions })
        } else {
            actions
        };
        let core = &self.nodes.page.core;
        let theme = Ident::new("theme", self.nodes.page.name.span());
        let mut params = args.clone();
        params.insert(slot.parent_at, syn::parse_quote!(__liuli_slot));
        let build = quote!(|#(#params),*| #core::scene::PageSlot::with_content(
            __liuli_slot, __liuli_theme, |#ui, __liuli_theme| {
                #[allow(unused_variables)]
                let #theme = __liuli_theme;
                let __liuli_key = #ui.container_key();
                #build Ok(())
            }
        ));
        Ok((build, actions))
    }

    fn decoder(&self, expr: &Expr) -> Expr {
        if matches!(expr, Expr::Path(_)) {
            return expr.clone();
        }
        self.action_expr(expr)
    }

    fn action_expr(&self, expr: &Expr) -> Expr {
        let mut expr = expr.clone();
        if let Some(group) = &self.nodes.page.inputs {
            let model = Ident::new("model", self.nodes.page.name.span());
            bindings::rewrite(&mut expr, |id| {
                let borrow = crate::member_accessor(id);
                (!self.nodes.indices.contains(id))
                    .then(|| syn::parse_quote!((*#group::#borrow(#model))))
            });
        }
        expr
    }

    fn runtime(&mut self, expr: &Expr) -> Expr {
        let mut e = expr.clone();
        let model = Ident::new("model", self.nodes.page.name.span());
        let opaque = bindings::rewrite(&mut e, |id| {
            if id == "model" || id == "values" {
                self.reads_model = true;
            }
            if matches!(id.to_string().as_str(), "model" | "values" | "theme" | "ui") {
                self.fixed = false;
            }
            if let Some(group) = &self.nodes.page.inputs
                && !self.nodes.indices.contains(id)
            {
                self.structural.insert(id.clone());
                self.fixed = false;
                let borrow = crate::member_accessor(id);
                Some(syn::parse_quote!((*#group::#borrow(#model))))
            } else {
                None
            }
        });
        self.reads_model |= opaque;
        self.fixed &= !opaque;
        e
    }

    fn control_key(&mut self, explicit: Option<&Expr>, ordinal: u32) -> Option<Tokens> {
        let core = &self.nodes.page.core;
        Some(if let Some(k) = explicit {
            let k = self.runtime(k);
            quote!(#k)
        } else if let Some(anchor) = self.row_site {
            let offset = ordinal - anchor;
            let stride = &self.stride;
            quote!(__liuli_row_key.sub(#offset + #stride * __LIULI_PAGE_SITES))
        } else if self.repeated != 0 || self.nodes.page.scene && self.nodes.page.name == "children"
        {
            return None;
        } else if self.nodes.page.scene && self.nodes.page.name == "fragment" {
            let stride = &self.stride;
            quote!(__liuli_base.sub(1 + #ordinal + #stride * __LIULI_PAGE_SITES))
        } else {
            let stride = &self.stride;
            quote!(#core::view::Key(u32::MAX - (#ordinal + #stride * __LIULI_PAGE_SITES)))
        })
    }

    fn modifier(&mut self, modifier: &Expr, ui: &Ident, key: &Tokens) -> Result<Tokens> {
        let mut call = self.runtime(modifier);
        let args = call_args(&mut call)?;
        args.insert(0, syn::parse_quote!(#key));
        args.insert(0, syn::parse_quote!(#ui));
        Ok(quote!(#call?;))
    }

    fn bind(&mut self, ui: &Ident, key: &Tokens, output: &Expr) -> Tokens {
        let core = &self.nodes.page.core;
        let program = self.runtime(output);
        quote!(if let Some(__liuli_program) = Option::<&'static #core::output::Output>::from(#program) {
            #ui.bind_output(#key, __liuli_values, __liuli_program)?;
        })
    }

    fn node(&mut self, n: &Node) -> Result<Code> {
        let core = &self.nodes.page.core;
        let ui = Ident::new("ui", self.nodes.page.name.span());
        let ordinal = self.ordinal;
        self.ordinal += 1;
        let key = self.control_key(n.key.as_ref(), ordinal).ok_or_else(|| {
            Error::new(
                n.kind.span(),
                "give a fragment or dynamic row node a stable key",
            )
        })?;
        let mut props = n.props.clone();
        // The output engine assigns one owner to the body and one to the
        // palette. A second independent body input participates in the mount.
        let other_body = ["samples", "widget", "output", "outputs"]
            .iter()
            .any(|p| props.contains_key(*p))
            || ["value", "text"]
                .iter()
                .filter_map(|p| props.get(*p))
                .any(|(_, v)| {
                    if let Expr::Lit(l) = v
                        && let Lit::Str(s) = &l.lit
                    {
                        return bindings::captures(s).is_ok_and(|fields| !fields.is_empty());
                    }
                    !bindings::reads(v).is_empty() || matches!(v, Expr::Reference(_))
                });
        if n.kind == "Root" {
            props.remove("on_action");
        }
        let (tracks, breakpoint) = if n.kind == "Grid" {
            let tracks = props.remove("tracks").map(|(_, v)| self.runtime(&v));
            let breakpoint = props.remove("breakpoint").map(|(_, v)| self.runtime(&v));
            if tracks.is_none() && breakpoint.is_some() {
                return Err(Error::new(
                    n.kind.span(),
                    "a responsive breakpoint requires base tracks",
                ));
            }
            (tracks, breakpoint)
        } else {
            (None, None)
        };
        self.fixed &= tracks.is_none();
        let mut decorations = Tokens::new();
        if let Some((_, modifier)) = props.remove("apply") {
            self.fixed = false;
            decorations.extend(self.modifier(&modifier, &ui, &quote!(__liuli_key))?);
        }
        // These are post-mount operations: they allocate in the owner's pools
        // and must go through Children, including during capacity planning.
        for (property, method) in [
            ("margin", "set_margin"),
            ("offset", "set_offset"),
            ("constraints", "set_layout_constraints"),
            ("aspect_ratio", "set_aspect_ratio"),
            ("sticky", "set_sticky"),
            ("anchor", "set_anchor"),
            ("z_index", "set_z_index"),
            ("hit_slop", "set_hit_slop"),
            ("paint_overflow", "set_paint_overflow"),
            ("proximity_hover", "set_proximity_hover"),
            ("edge_pan", "set_edge_pan"),
            ("surface", "decorate"),
            ("revision", "set_custom_rev"),
            ("custom_target", "set_custom_target"),
            ("layout_motion", "set_layout_motion"),
            ("flow_collapse_y", "set_flow_collapse_y"),
            ("layer", "animate_layer"),
            ("layer_transform", "animate_layer_transform"),
        ] {
            if let Some((id, v)) = props.remove(property) {
                self.fixed = false;
                let value = self.runtime(&v);
                let method = Ident::new(method, id.span());
                let args = if let Expr::Tuple(t) = value {
                    let elems = t.elems;
                    quote!(#elems)
                } else {
                    quote!(#value)
                };
                decorations.extend(quote!(#ui.#method(__liuli_key, #args)?;));
            }
        }
        // An item in a runtime iterator cannot be captured in a static Output.
        // Its collection already invalidates the layout; apply its body at mount.
        for prop in ["widget", "samples"] {
            if props.get(prop).is_some_and(|(_, v)| {
                let (ids, opaque) = bindings::dependencies(v);
                opaque || ids.iter().any(|id| self.nodes.indices.contains(id))
            }) {
                let (_, v) = props.remove(prop).unwrap();
                let v = self.runtime(&v);
                self.fixed = false;
                if prop == "widget" {
                    decorations.extend(quote!(#ui.page_widget(__liuli_key,#v)?;));
                } else if matches!(v, Expr::Closure(_)) {
                    decorations.extend(quote!(#ui.page_samples(__liuli_key,#v)?;));
                } else {
                    decorations.extend(
                        quote!(#ui.page_samples(__liuli_key,|out| (#v).copy_ordered(out))?;),
                    );
                }
            }
        }
        for (prop, v) in props.values_mut() {
            let (reads, opaque) = bindings::dependencies(v);
            let local = reads.iter().any(|id| self.nodes.indices.contains(id));
            let routed = (!crate::syntax::is_container(&n.kind) || n.kind == "Native")
                && matches!(
                    prop.to_string().as_str(),
                    "text"
                        | "value"
                        | "checked"
                        | "fg"
                        | "palette"
                        | "widget"
                        | "samples"
                        | "output"
                        | "outputs"
                );
            if prop == "text"
                && let Expr::Lit(l) = v
                && let Lit::Str(s) = &l.lit
            {
                let names = bindings::captures(s)?;
                if names.iter().any(|id| self.nodes.indices.contains(id)) {
                    self.fixed = false;
                    let args = names
                        .iter()
                        .map(|id| {
                            let val = self.runtime(&syn::parse_quote!(#id));
                            quote!(#id = #val)
                        })
                        .collect::<Vec<_>>();
                    *v = syn::parse_quote!(#ui.text_fmt(format_args!(#s, #(#args),*))?);
                }
                continue;
            }
            if !routed || local || opaque || prop == "checked" && other_body {
                *v = self.runtime(v);
                let text_ref = matches!(v, Expr::Call(call) if matches!(&*call.func,
                    Expr::Path(path) if path.path.segments.iter().rev().nth(1).is_some_and(|s| s.ident == "TextRef")));
                if !self.nodes.page.scene
                    && prop == "text" && !text_ref
                    && local
                    && !reads.iter().any(|id| id == "ui")
                {
                    *v = syn::parse_quote!(#ui.text_fmt(format_args!("{}", #v))?);
                }
            }
        }
        let decl = Node {
            kind: n.kind.clone(),
            key: None,
            props,
            children: Vec::new(),
            handlers: Vec::new(),
        };
        let node =
            self.nodes
                .declaration(&decl, &quote!(__liuli_key), &quote!(#core::view::Key(0)))?;
        let row_root = self.repeated != 0 && self.row_site.is_none();
        if row_root {
            self.row_site = Some(ordinal);
        }
        let kids = self.children(&n.children)?;
        if row_root {
            self.row_site = None;
        }
        let anchor = row_root.then(|| quote!(let __liuli_row_key = __liuli_key;));
        let children = kids.build;
        let inside = (n.kind == "Root").then_some(&decorations);
        let after = (n.kind != "Root").then_some(&decorations);
        let body = quote!(|#ui| { let _ = &#ui; #inside #children Ok(()) });
        let mount = if n.kind == "Root" {
            quote!(#node.mount_root(__liuli_out, __liuli_key, __liuli_theme, #body)?;)
        } else if let Some(tracks) = tracks {
            if let Some(bp) = breakpoint {
                quote!(#ui.responsive_grid(__liuli_key, #tracks, #bp, #node.styled(__liuli_theme), #body)?;)
            } else {
                quote!(#ui.grid_tracks(__liuli_key, #tracks, #node.styled(__liuli_theme), #body)?;)
            }
        } else if n.children.is_empty() {
            quote!(#node.mount_empty(#ui, __liuli_key, __liuli_theme, __liuli_values)?;)
        } else {
            quote!(#node.mount_container(#ui, __liuli_key, __liuli_theme, #body)?;)
        };
        let own = handlers(self.nodes.page, n, &key, &self.nodes.indices);
        let sub = if row_root && !kids.actions.is_empty() {
            let actions = kids.actions;
            quote!({ let __liuli_row_key = #key; #actions })
        } else {
            kids.actions
        };
        let actions = (!own.is_empty() || !sub.is_empty()).then(|| quote!({ #own #sub }));
        Ok(Code {
            build: quote!({ let __liuli_key = #key; #anchor #mount #after }),
            actions: quote!(#actions),
        })
    }

    fn children(&mut self, children: &[Child]) -> Result<Code> {
        enum Entry<'a> {
            Local(&'a syn::Local, Vec<Ident>),
            Child(Code),
        }
        let mut entries = Vec::new();
        for child in children {
            if let Child::Dynamic(Dynamic::Local(local)) = child {
                self.fixed = false;
                let names = bindings::pattern_names(&local.pat);
                self.nodes.indices.extend(names.iter().cloned());
                entries.push(Entry::Local(local, names));
            } else {
                entries.push(Entry::Child(self.child(child)?));
            }
        }
        let mut out = Code::default();
        // Work backwards so an initializer sees the same outer bindings as its
        // declaration, including when a later `let` shadows one of them.
        for entry in entries.into_iter().rev() {
            let mut prefix = match entry {
                Entry::Child(code) => code,
                Entry::Local(original, names) => {
                    self.nodes
                        .indices
                        .truncate(self.nodes.indices.len() - names.len());
                    let used = |code: &Tokens| -> Result<bool> {
                        Ok(bindings::local_reads(code)?
                            .iter()
                            .any(|id| names.contains(id)))
                    };
                    let in_actions = used(&out.actions)?;
                    let mut code = Code::default();
                    if in_actions {
                        let mut local = original.clone();
                        if let Some(init) = &mut local.init {
                            *init.expr = self.action_expr(&init.expr);
                        }
                        code.actions = quote!(#local);
                    }
                    // Preserve standalone build statements, but don't subscribe
                    // the layout to an initializer used exclusively by an action.
                    let guards_build = original.init.as_ref().is_some_and(|i| i.diverge.is_some());
                    if !in_actions || guards_build || used(&out.build)? {
                        let mut local = original.clone();
                        if let Some(init) = &mut local.init {
                            *init.expr = self.runtime(&init.expr);
                        }
                        code.build = quote!(#[allow(unused_variables)] #local);
                    }
                    code
                }
            };
            prefix.build.extend(out.build);
            prefix.actions.extend(out.actions);
            out = prefix;
        }
        Ok(out)
    }

    fn child(&mut self, c: &Child) -> Result<Code> {
        let ui = Ident::new("ui", self.nodes.page.name.span());
        self.fixed &= !matches!(c, Child::Dynamic(_));
        match c {
            Child::Dynamic(Dynamic::Local(_)) => unreachable!("scoped in children"),
            Child::Dynamic(Dynamic::Bind { target, output }) => {
                let key = self.runtime(target);
                Ok(Code {
                    build: self.bind(&ui, &quote!(#key), output),
                    actions: Tokens::new(),
                })
            }
            Child::Dynamic(Dynamic::NamedWidget { path, node, action }) => {
                let core = &self.nodes.page.core;
                let mut schema = path.clone();
                schema.segments.last_mut().unwrap().arguments = syn::PathArguments::None;
                let mut fields = Tokens::new();
                let mut actions = Tokens::new();
                let mut modifier = Tokens::new();
                let mut outputs = Tokens::new();
                let ordinal = self.ordinal;
                self.ordinal += 1;
                let key = self.control_key(node.key.as_ref(), ordinal);
                let row_root = self.repeated != 0 && self.row_site.is_none() && node.key.is_some();
                let anchor = row_root.then(|| quote!(let __liuli_row_key = #key;));
                let mounted_key = node
                    .key
                    .as_ref()
                    .map(|_| quote!(let __liuli_widget_key = #key;));
                let mounted = if mounted_key.is_some() {
                    Some(quote!(__liuli_widget_key))
                } else {
                    key.clone()
                };
                let build_anchor =
                    row_root.then(|| quote!(let __liuli_row_key = __liuli_widget_key;));
                let auto_key = if node.key.is_some() {
                    fields.extend(quote!(key: __liuli_widget_key;));
                    None
                } else {
                    key.as_ref()
                };
                if row_root {
                    self.row_site = Some(ordinal);
                }
                for (name, expr) in &node.props {
                    if name == "apply" || name == "output" || name == "outputs" {
                        let target = mounted.as_ref().ok_or_else(|| {
                            Error::new(name.span(), "give the control a stable target key")
                        })?;
                        if name == "apply" {
                            modifier = self.modifier(expr, &ui, target)?;
                        } else if name == "output" {
                            outputs.extend(self.bind(&ui, target, expr));
                        } else {
                            let Expr::Array(programs) = expr else {
                                return Err(Error::new_spanned(expr, "expected [&PROGRAM, ...]"));
                            };
                            for program in &programs.elems {
                                outputs.extend(self.bind(&ui, target, program));
                            }
                        }
                        continue;
                    }
                    let value = if let Expr::Macro(m) = expr
                        && m.mac.path.is_ident("slot")
                    {
                        let slot = m.mac.parse_body_with(|input: syn::parse::ParseStream| {
                            crate::syntax::Slot::parse(input, core)
                        })?;
                        let (callback, routes) = self.slot(slot, &ui)?;
                        actions.extend(routes);
                        callback
                    } else if let Expr::Block(block) = expr
                        && block.label.is_none()
                        && let Ok(slot) = syn::parse::Parser::parse2(
                            |input: syn::parse::ParseStream| {
                                crate::syntax::Slot::parse(input, core)
                            },
                            {
                                let stmts = &block.block.stmts;
                                quote!(#(#stmts)*)
                            },
                        )
                    {
                        // `{}` and `{ Label {} }` are valid Rust expressions too.
                        // Only the provider knows whether this field takes content.
                        let (callback, routes) = self.slot(slot, &ui)?;
                        if !routes.is_empty() {
                            actions.extend(quote!(#schema!(@block #name [{#routes}] [()]);));
                        }
                        let value = self.runtime(expr);
                        quote!(#schema!(@block #name [#callback] [#value]))
                    } else {
                        let value = self.runtime(expr);
                        if name == "width" || name == "height" {
                            crate::native::length(core, &value)
                        } else {
                            quote!(#value)
                        }
                    };
                    fields.extend(quote!(#name: #value;));
                }
                if row_root {
                    self.row_site = None;
                }
                let needs_target =
                    (!node.handlers.is_empty() || !modifier.is_empty() || !outputs.is_empty())
                        .then(|| quote!(!));
                if !node.handlers.is_empty() {
                    let target = key.as_ref().ok_or_else(|| {
                        Error::new(
                            node.kind.span(),
                            "give the control a stable key, or supply a decoder for its part keys",
                        )
                    })?;
                    if !node.props.iter().any(|(name, _)| name == "input") {
                        let flags = node
                            .handlers
                            .iter()
                            .filter_map(|h| h.input_flag())
                            .collect::<BTreeSet<_>>();
                        if !flags.is_empty() {
                            let flags = flags
                                .into_iter()
                                .map(|flag| Ident::new(flag, node.kind.span()));
                            modifier.extend(
                                quote!(#ui.page_gestures(#mounted, #core::input::InputSpec {
                                #(#flags: true,)* ..#core::input::InputSpec::READ_ONLY
                            })?;),
                            );
                        }
                    }
                    actions.extend(handlers(self.nodes.page, node, target, &self.nodes.indices));
                }
                if let Some(handler) = action {
                    let handler = self.decoder(handler);
                    actions.extend(
                        quote!(if let Some(msg) = (#handler)(__liuli_event) { return Some(msg); }),
                    );
                }
                let actions = (!actions.is_empty()).then(|| quote!({ #anchor #actions }));
                Ok(Code {
                    build: quote!({ #mounted_key #build_anchor #schema!([#core::output::widget_call] [#core] #path, #ui, __liuli_theme, [#needs_target #auto_key], {#fields})?; #modifier #outputs }),
                    actions: quote!(#actions),
                })
            }
            Child::Dynamic(Dynamic::Include(expr)) => {
                let core = &self.nodes.page.core;
                let fragment = self.runtime(expr);
                Ok(Code {
                    build: quote!(#core::scene::Fragment::mount(#fragment, #ui, __liuli_theme, __liuli_values)?;),
                    actions: quote!(if let Some(msg) = #core::scene::ActionRoute::dispatch(&(#fragment), __liuli_event) { return Some(msg); }),
                })
            }
            Child::Node(n) => self.node(n),
            Child::Repeat {
                index,
                end,
                children,
            } => {
                let outer = self.stride.clone();
                self.stride = quote!((#outer * (#end as u32) + #index as u32));
                self.nodes.indices.push(index.clone());
                let Code { build, actions } = self.children(children)?;
                self.nodes.indices.pop();
                self.stride = outer;
                let walk = |body: Tokens| quote!(for #index in 0usize..const { #end } { #body });
                let actions = (!actions.is_empty()).then(|| walk(actions));
                Ok(Code {
                    build: walk(build),
                    actions: quote!(#actions),
                })
            }
            Child::Dynamic(Dynamic::Branch { condition, yes, no }) => {
                let condition = self.runtime(condition);
                let a = self.branch_children(yes)?;
                let b = self.branch_children(no)?;
                let (ab, bb) = (a.build, b.build);
                let (aa, ba) = (a.actions, b.actions);
                let select = if no.is_empty() {
                    quote!(#ui.optional(#condition))
                } else {
                    quote!(#ui.variant(#condition, &[true,false]))
                };
                let actions = (!aa.is_empty() || !ba.is_empty())
                    .then(|| quote!(if #condition { #aa } else { #ba }));
                Ok(Code {
                    build: quote!(if #select { #ab } else { #bb }),
                    actions: quote!(#actions),
                })
            }
            Child::Dynamic(Dynamic::Match {
                value,
                samples,
                arms,
            }) => {
                let value = self.runtime(value);
                let mut builds = Vec::new();
                let mut handlers = Vec::new();
                let mut has_handlers = false;
                let mut patterns = Vec::new();
                for (pattern, children) in arms {
                    let locals = bindings::pattern_names(pattern);
                    if !locals.is_empty() && samples.is_none() {
                        return Err(Error::new_spanned(
                            pattern,
                            "use variants([sample, ...]) to plan data-bearing match arms",
                        ));
                    }
                    let outer = self.nodes.indices.len();
                    self.nodes.indices.extend(locals);
                    let code = self.branch_children(children)?;
                    self.nodes.indices.truncate(outer);
                    builds.push(code.build);
                    has_handlers |= !code.actions.is_empty();
                    handlers.push(code.actions);
                    patterns.push(pattern);
                }
                let build = if let Some(samples) = samples {
                    quote!({
                        let domain = &#samples;
                        match #ui.variant_with(#value, domain.len(), |i| domain[i].clone()) {
                            #(#patterns => { #builds })*
                        }
                    })
                } else {
                    let len = builds.len();
                    let tags: Vec<_> = (0..len).collect();
                    quote!({
                        let selected = match #value { #(#patterns => #tags,)* };
                        match #ui.variant_with(selected, #len, |i| i) {
                            #(#tags => { #builds })* _ => unreachable!(),
                        }
                    })
                };
                let dispatch =
                    has_handlers.then(|| quote!(match #value { #(#patterns => { #handlers })* }));
                Ok(Code {
                    build,
                    actions: quote!(#dispatch),
                })
            }
            Child::Dynamic(Dynamic::Rows {
                item,
                items,
                limit,
                sample,
                children,
            }) => {
                let items = self.runtime(items);
                self.repeated += 1;
                let outer_row = self.row_site.take();
                self.nodes.indices.push(item.clone());
                let Code { build, actions } = self.branch_children(children)?;
                self.nodes.indices.pop();
                self.row_site = outer_row;
                self.repeated -= 1;
                let actions = (!actions.is_empty()).then(|| quote!(for #item in (#items).into_iter().take(const { #limit }) { #actions }));
                let build = if let Some(sample) = sample {
                    quote!(#ui.bounded_rows(__liuli_key, #items, const { #limit }, #sample, |#ui,#item| { #build Ok(()) })?;)
                } else if let Expr::Range(r) = &items
                    && matches!(r.limits, syn::RangeLimits::HalfOpen(_))
                    && let Some(Expr::Lit(start)) = r.start.as_deref()
                    && matches!(&start.lit,Lit::Int(i) if i.base10_digits()=="0")
                    && let Some(end) = &r.end
                {
                    quote!({
                        let len: usize = #end;
                        const LIMIT: usize = #limit;
                        if len > LIMIT { return Err(#ui.business_limit(__liuli_key)); }
                        for #item in 0..#ui.for_capacity(len, LIMIT) { #build }
                    })
                } else {
                    return Err(Error::new_spanned(
                        items,
                        "use bounded(MAX, sample_at) to plan rows even when the collection is empty",
                    ));
                };
                Ok(Code {
                    build,
                    actions: quote!(#actions),
                })
            }
        }
    }
}

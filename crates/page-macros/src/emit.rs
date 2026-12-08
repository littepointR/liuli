use crate::{
    bindings,
    syntax::{Child, Node, Page},
};
use proc_macro2::{Span, TokenStream as Tokens};
use quote::{format_ident, quote, quote_spanned};
use syn::{Error, Expr, Ident, Lit, Result};

pub fn page(page: &Page) -> Result<Tokens> {
    let core = &page.core;
    let name = &page.name;
    let vis = &page.vis;
    let attrs = &page.attrs;
    let cfg = page.cfg();
    let nodes = format_ident!("__LIULI_{}_NODES", name);
    let root = &page.root;
    let mut compiler = Compiler::new(page);
    let writes = compiler.write(root, &quote!(()))?;
    let count = count(&root.children);
    let slot = &compiler.slot;
    let base = &compiler.auto_base;
    let reservations = reserve_keys(root);
    let content = match compact_requirement(page) {
        Some(reason) => {
            let message = format!("page {name} requires {reason} in its storage profile");
            quote!(Err(#message))
        }
        None => quote!(Ok(&const { #core::view::fixed_page::PageNode::literal_table::<{
            #core::view::fixed_page::PageNode::literal_count(&#nodes)
        }>(&#nodes) })),
    };
    let glue = compiler.app()?;
    Ok(quote! {
        #(#cfg)*
        #[allow(dead_code, non_upper_case_globals)]
        const #base: u32 = {
            // There are at most N explicit keys, so one of N+1 disjoint
            // N-key blocks is free. Keep the full u32 space for explicit keys.
            const __LIULI_PAGE_LEN: usize = 1 + #count;
            let mut __liuli_used = [false; __LIULI_PAGE_LEN + 1];
            #reservations
            let mut block = 0usize;
            while __liuli_used[block] { block += 1; }
            u32::MAX - (block * __LIULI_PAGE_LEN) as u32
        };
        #(#cfg)*
        #[doc(hidden)]
        #[allow(non_upper_case_globals)]
        const #nodes: [#core::view::fixed_page::PageNode; 1 + #count] = {
            let mut __liuli_nodes = [#core::view::fixed_page::PageNode::root(
                #core::view::Key(0), #core::props::Props::new()
            ); 1 + #count];
            let mut #slot = 0usize;
            #writes
            __liuli_nodes
        };
        #(#attrs)*
        #vis static #name: #core::view::FixedPage<
            { #nodes.len() },
            { #core::view::fixed_page::PageNode::binding_count(&#nodes) },
            { #core::view::fixed_page::PageNode::subscriber_words(&#nodes) },
            { #core::view::fixed_page::PageNode::range_count(&#nodes) },
        > = {
            struct Definition {}
            impl #core::view::fixed_page::PageDefinition<{ #nodes.len() }> for Definition {
                const NODES: [#core::view::fixed_page::PageNode; #nodes.len()] = #nodes;
                const CONTENT: Result<&'static [#core::view::PageContent], &'static str> = #content;
            }
            #core::view::FixedPage::from_definition::<Definition>()
        };
        #glue
    })
}

fn reserve_keys(node: &Node) -> Tokens {
    fn child_keys(child: &Child) -> Tokens {
        match child {
            Child::Dynamic(_) => unreachable!("validated fixed page"),
            Child::Node(n) => reserve_keys(n),
            Child::Repeat {
                index,
                end,
                children,
            } => {
                let body: Tokens = children.iter().map(child_keys).collect();
                if body.is_empty() {
                    body
                } else {
                    repeat(index, end, body)
                }
            }
        }
    }
    let reserve = node.key.as_ref().map(|key| {
        quote! {{
            let block = (u32::MAX - (#key).0) as usize / __LIULI_PAGE_LEN;
            if block < __liuli_used.len() { __liuli_used[block] = true; }
        }}
    });
    let children = node.children.iter().map(child_keys);
    quote!(#reserve #(#children)*)
}

fn repeat(index: &Ident, end: &Expr, body: Tokens) -> Tokens {
    quote! {{
        let __liuli_end: usize = #end;
        let mut #index = 0usize;
        while #index < __liuli_end { #body #index += 1; }
    }}
}

fn count(children: &[Child]) -> Tokens {
    let terms = children.iter().map(|child| match child {
        Child::Dynamic(_) => unreachable!("validated fixed page"),
        Child::Node(n) => {
            let children = count(&n.children);
            quote!((1 + #children))
        }
        Child::Repeat {
            index,
            end,
            children,
        } => {
            let inner = count(children);
            let walk = repeat(index, end, quote!(__liuli_size += #inner;));
            quote!({ let mut __liuli_size = 0usize; #walk __liuli_size })
        }
    });
    quote!((0usize #(+ #terms)*))
}

pub(crate) struct Compiler<'a> {
    pub page: &'a Page,
    slot: Ident,
    auto_base: Ident,
    pub indices: Vec<Ident>,
    pub runtime: bool,
}

impl<'a> Compiler<'a> {
    pub fn new(page: &'a Page) -> Self {
        Self {
            page,
            slot: Ident::new("__liuli_slot", Span::mixed_site()),
            auto_base: format_ident!("__LIULI_{}_KEY_BASE", page.name),
            indices: Vec::new(),
            runtime: false,
        }
    }

    fn key(&self, n: &Node) -> Tokens {
        let core = &self.page.core;
        let slot = &self.slot;
        let base = &self.auto_base;
        n.key
            .as_ref()
            .map(|key| quote!(#key))
            .unwrap_or_else(|| quote!(#core::view::Key(#base - #slot as u32)))
    }

    fn write(&mut self, n: &Node, parent: &Tokens) -> Result<Tokens> {
        let slot = &self.slot;
        let key = self.key(n);
        let local_key = Ident::new("__liuli_key", Span::mixed_site());
        let parent_key = Ident::new("__liuli_parent", Span::mixed_site());
        let insert = self.declaration(n, &quote!(#local_key), &quote!(#parent_key))?;
        let slot = slot.clone();
        let mut children = Tokens::new();
        for child in &n.children {
            children.extend(self.child(child, &quote!(#local_key))?);
        }
        Ok(quote! {{
            let #parent_key = #parent;
            let #local_key = #key;
            __liuli_nodes[#slot] = #insert;
            #slot += 1;
            #children
        }})
    }

    pub fn declaration(&self, n: &Node, local_key: &Tokens, parent_key: &Tokens) -> Result<Tokens> {
        let core = &self.page.core;
        let kind = &n.kind;
        let constructor = quote!(#core::view::fixed_page::PageNode);
        if n.props.contains_key("align")
            && (n.props.contains_key("align_cross") || n.props.contains_key("justify"))
        {
            return Err(Error::new(
                n.props["align"].0.span(),
                "choose align or individual axes",
            ));
        }
        if n.props.contains_key("palette") && n.props.contains_key("fg") {
            return Err(Error::new(
                n.props["palette"].0.span(),
                "choose fg or the full palette",
            ));
        }
        let typed = matches!(
            kind.to_string().as_str(),
            "Root" | "Column" | "Button" | "Label" | "Slider"
        );
        if kind != "Native"
            && let Some((_, base)) = n.props.get("props")
        {
            let node = if kind == "Root" {
                quote!(#constructor::raw_root(#local_key, #base))
            } else {
                quote!(#constructor::child(#local_key, #parent_key, #core::view::NodeKind::#kind, #base))
            };
            return crate::native::finish(self, n, node, false);
        }
        let props = if typed { self.props(n)? } else { Tokens::new() };
        let insert = match kind.to_string().as_str() {
            "Root" => quote!(#constructor::root(#local_key, #props)),
            "Column" => quote!(#constructor::column(#local_key, #parent_key, #props)),
            "Slider" if self.runtime => {
                quote!(#constructor::leaf(#local_key, #parent_key, #props.checked_range()?.fixed()))
            }
            "Native" => {
                let get = |name: &str| {
                    n.props.get(name).map(|(_, v)| v).ok_or_else(|| {
                        Error::new(kind.span(), format!("Native requires `{name}: …;`"))
                    })
                };
                let (kind, props) = (get("kind")?, get("props")?);
                quote!(#constructor::child(#local_key, #parent_key, #kind, #props))
            }
            _ if typed => quote!(#constructor::leaf(#local_key, #parent_key, #props.fixed())),
            _ => {
                let input = match kind.to_string().as_str() {
                    "Toggle" => quote!(.input(#core::input::InputSpec::TOGGLE)),
                    "Tab" => quote!(.input(#core::input::InputSpec::TRIGGER)),
                    _ => Tokens::new(),
                };
                quote!(#constructor::named(#local_key, #parent_key, #core::view::NodeKind::#kind, #core::view::NodeProps::new()#input))
            }
        };
        let node = crate::native::finish(self, n, insert, typed)?;
        let literal = n.props.iter().any(|(name, (_, value))| literal_content(n, name, value));
        Ok(if !self.runtime && literal {
            quote!((#node).with_literal_content())
        } else {
            node
        })
    }

    fn child(&mut self, child: &Child, parent: &Tokens) -> Result<Tokens> {
        match child {
            Child::Dynamic(_) => Err(Error::new(
                self.page.name.span(),
                "use page! for dynamic children and composite widgets",
            )),
            Child::Node(n) => self.write(n, parent),
            Child::Repeat {
                index,
                end,
                children,
            } => {
                self.indices.push(index.clone());
                let mut body = Tokens::new();
                for child in children {
                    body.extend(self.child(child, parent)?);
                }
                self.indices.pop();
                Ok(repeat(index, end, body))
            }
        }
    }

    fn props(&self, n: &Node) -> Result<Tokens> {
        let core = &self.page.core;
        let kind = &n.kind;
        let mut builder = quote!(#core::props::Props::<#core::props::#kind>::new());
        if kind == "Root" {
            builder
                .extend(quote!(.size(#core::view::Length::Fill(1), #core::view::Length::Fill(1))));
        } else if kind == "Slider" {
            builder.extend(quote!(.focusable(true)));
        }
        // An InputSpec supplies the defaults for the individual input flags.
        // Named properties keep precedence regardless of declaration order.
        if let Some((_, input)) = n.props.get("input") {
            builder.extend(quote!(.input(#input)));
        }
        for (prop, value) in n.props.values() {
            if crate::native::extension(self, n, prop, value) {
                continue;
            }
            let name = prop.to_string();
            let method = match name.as_str() {
                "align" if kind == "Column" => {
                    let v = simple_ident(value).ok_or_else(|| {
                        Error::new_spanned(value, "expected Start, Center or End")
                    })?;
                    quote!(.justify(#core::view::Justify::#v).align_cross(#core::view::Align::#v))
                }
                "range" | "step" if kind == "Slider" => {
                    if name == "step" && n.props.contains_key("range") {
                        continue;
                    }
                    crate::native::range(n)?
                }
                "width" | "height" => {
                    let value = crate::native::length(core, value);
                    quote!(.#prop(#value))
                }
                "padding" if matches!(value, Expr::Lit(_)) => {
                    quote!(.padding(#core::view::EdgeInsets::all(#value)))
                }
                "parts" => quote!(.with_parts(#value)),
                "focus_ring" | "border" => {
                    let Expr::Tuple(tuple) = value else {
                        return Err(Error::new_spanned(value, "expected a pair"));
                    };
                    let args = &tuple.elems;
                    quote!(.#prop(#args))
                }
                "variant" if kind == "Label" && simple_ident(value).is_some_and(|v|
                    matches!(v.to_string().as_str(), "Paragraph" | "Title" | "Caption")
                ) => quote!(.variant(#core::props::LabelVariant::#value)),
                "variant"
                    if kind == "Button" && simple_ident(value).is_some_and(|v| {
                        matches!(
                            &*v.to_string(),
                            "Surface" | "Primary" | "Secondary" | "Outline" | "Ghost" | "Danger"
                        )
                    }) =>
                {
                    quote!(.variant(#core::props::ButtonVariant::#value))
                }
                "value" | "text" | "fg" | "palette" => {
                    let value = self.binding(kind, prop, value)?;
                    quote!(.#prop(#value))
                }
                "input" => continue,
                "visible" | "smooth_corners" | "padding" | "bg" | "radius" | "accent"
                | "stack_align" | "theme_id" | "dir" | "clip_children" | "monochrome"
                | "align_cross" | "gap" | "justify" | "variant" | "checked" | "ellipsis"
                | "wrap" | "icon" | "fit_font" | "max_lines" | "font" | "text_align"
                | "enabled" | "clickable" | "focusable" => {
                    quote_spanned!(prop.span()=> .#prop(#value))
                }
                _ => {
                    return Err(Error::new(
                        prop.span(),
                        format!("unknown {kind} property `{prop}`"),
                    ));
                }
            };
            builder.extend(method);
        }
        Ok(builder)
    }

    pub fn binding(&self, kind: &Ident, prop: &Ident, value: &Expr) -> Result<Tokens> {
        let core = &self.page.core;
        if prop == "text"
            && let Expr::Lit(l) = value
            && let Lit::Str(s) = &l.lit
        {
            return bindings::text(self.page, &quote!(#core::view::NodeKind::#kind), s);
        }
        if self.page.inputs.is_none() {
            return Ok(quote!(#value));
        }
        let mut names = bindings::reads(value);
        names.retain(|id| !self.indices.contains(id));
        if names.is_empty() {
            return Ok(quote!(#value));
        }
        let sources = bindings::sources(self.page, &names)?;
        let node_kind = quote!(#core::view::NodeKind::#kind);
        let program = match prop.to_string().as_str() {
            "fg" | "value" if simple_ident(value).is_some() => {
                // Single-field colors and slider values share the compact native emitters.
                let source = bindings::field(self.page, &names[0])?;
                if prop == "fg" {
                    quote!(#core::output::Output::foreground::<#core::props::#kind>(#source))
                } else {
                    quote!(#core::output::Output::slider(#source))
                }
            }
            "fg" => quote!(#core::output!(foreground(#node_kind), [#(#sources),*], #value)),
            "value" => quote!(#core::output!(slider, [#(#sources),*], #value)),
            "palette" => quote!(#core::output!(palette(#node_kind), [#(#sources),*], #value)),
            "text" if simple_ident(value).is_some() => {
                quote!(#core::output!(text(#node_kind), [#(ref #sources),*], "{}", #value))
            }
            "text" => quote!(#core::output!(text(#node_kind), [#(#sources),*], "{}", #value)),
            _ => unreachable!(),
        };
        Ok(quote!(&const { #program }))
    }

    fn app(&self) -> Result<Tokens> {
        let page = self.page;
        let core = &page.core;
        let name = &page.name;
        let cfg = page.cfg();
        let crate::theme::Mount {
            state,
            selection,
            computed,
            build,
        } = crate::theme::compile(page)?;
        let mount = format_ident!("__LIULI_{}_MOUNT", name);
        let scope = page
            .inputs
            .as_ref()
            .map(|group| quote!(#group::PAGE))
            .unwrap_or(quote!(0));
        let read = page
            .inputs
            .as_ref()
            .map(|group| quote!(#group::read))
            .unwrap_or(quote!(|_, _| None));
        let mut actions = Tokens::new();
        let model = Ident::new("model", name.span());
        let slot = &self.slot;
        if has_handlers(&page.root) {
            actions = self.dispatch(&page.root, &mut Vec::new());
        }
        Ok(quote! {
            #(#cfg)*
            #[doc(hidden)]
            #[allow(non_upper_case_globals, dead_code)]
            const #mount: #core::output::PageMount<#state> = #core::output::PageMount {
                scope: #scope,
                selection: #selection,
                computed: #computed,
                build: #build,
            };
            #(#cfg)*
            #[allow(unused_macros)]
            macro_rules! #name {
                () => {
                    type ViewState = #state;
                    const OUTPUT_VIEW: Option<#core::output::OutputView<Self::Model,Self::ViewState>> = Some(
                        #core::output::OutputView::declared_fixed(
                            #read, &#name, #mount,
                        )
                    );
                    fn on_action(#model: &Self::Model, __liuli_event: #core::input::UiAction) -> Option<Self::Msg> {
                        let _ = #model;
                        let mut #slot = 0usize;
                        #actions
                        None
                    }
                };
            }
        })
    }

    fn dispatch(&self, n: &Node, locals: &mut Vec<Ident>) -> Tokens {
        let slot = &self.slot;
        let key = self.key(n);
        let handler = handlers(self.page, n, &key, locals);
        let children = self.dispatch_children(&n.children, locals);
        quote!(#handler #slot += 1; #children)
    }

    fn dispatch_children(&self, children: &[Child], locals: &mut Vec<Ident>) -> Tokens {
        let slot = &self.slot;
        children
            .iter()
            .map(|child| match child {
                Child::Dynamic(_) => unreachable!("validated fixed page"),
                Child::Node(n) if has_handlers(n) => self.dispatch(n, locals),
                Child::Repeat {
                    index,
                    end,
                    children,
                } if children.iter().any(child_handles) => {
                    locals.push(index.clone());
                    let body = self.dispatch_children(children, locals);
                    locals.pop();
                    repeat(index, end, body)
                }
                other => {
                    let count = count(std::slice::from_ref(other));
                    quote!(#slot += #count;)
                }
            })
            .collect()
    }
}

fn child_handles(c: &Child) -> bool {
    match c {
        Child::Dynamic(_) => unreachable!("validated fixed page"),
        Child::Node(n) => has_handlers(n),
        Child::Repeat { children, .. } => children.iter().any(child_handles),
    }
}

fn has_handlers(n: &Node) -> bool {
    !n.handlers.is_empty() || n.children.iter().any(child_handles)
}

fn literal_content(n: &Node, name: &str, expr: &Expr) -> bool {
    match (name, expr) {
        ("text", Expr::Lit(lit)) if n.kind == "Label" => matches!(&lit.lit, Lit::Str(s)
            if bindings::captures(s).is_ok_and(|fields| fields.is_empty())),
        ("value", Expr::Lit(lit)) if n.kind == "ProgressBar" => matches!(lit.lit, Lit::Int(_)),
        _ => false,
    }
}

fn compact_requirement(page: &Page) -> Option<String> {
    fn children(nodes: &[Child], inputs: bool) -> Option<String> {
        nodes.iter().find_map(|child| match child {
            Child::Node(node) => check(node, inputs),
            Child::Repeat { children: nodes, .. } => children(nodes, inputs),
            Child::Dynamic(_) => Some("dynamic structure".into()),
        })
    }
    fn check(node: &Node, inputs: bool) -> Option<String> {
        if !matches!(node.kind.to_string().as_str(), "Root" | "Row" | "Column" | "Label" | "ProgressBar" | "Custom") {
            return Some(format!("the {} control", node.kind));
        }
        if let Some(handler) = node.handlers.first() {
            return Some(format!("the {} event on {}", handler.variant, node.kind));
        }
        for (name, (_, value)) in &node.props {
            let routed = match (name.as_str(), value) {
                ("output" | "outputs", _) => true,
                ("variant", _) if node.kind == "Label" => true,
                ("text", value) if !matches!(value, Expr::Lit(_)) => inputs && !bindings::reads(value).is_empty(),
                ("value", _) => inputs && !bindings::reads(value).is_empty(),
                ("text", Expr::Lit(lit)) => matches!(&lit.lit, Lit::Str(s)
                    if inputs && bindings::captures(s).is_ok_and(|fields| !fields.is_empty())),
                _ => false,
            };
            if !routed && !literal_content(node, name, value) {
                return Some(format!("the {} property on {}", name, node.kind));
            }
        }
        children(&node.children, inputs)
    }
    if page.theme.is_some() {
        Some("a page theme".into())
    } else {
        check(&page.root, page.inputs.is_some())
    }
}
pub fn handlers<P>(page: &Page, node: &Node<P>, key: &Tokens, locals: &[Ident]) -> Tokens {
    if node.handlers.is_empty() {
        return Tokens::new();
    }
    let core = &page.core;
    let model = Ident::new("model", page.name.span());
    let arms = node.handlers.iter().map(|h| {
        let variant = &h.variant;
        let args = h.arg.as_ref().map(|arg| quote!((#arg)));
        let mut msg = h.message.clone();
        bindings::rewrite(&mut msg, |id| {
            let group = page.inputs.as_ref()?;
            let borrow = crate::member_accessor(id);
            (id != "model" && Some(id) != h.arg.as_ref() && !locals.contains(id))
                .then(|| syn::parse_quote!((*#group::#borrow(#model))))
        });
        quote!(#core::input::ActionKind::#variant #args => return Some(#msg),)
    });
    quote!(if __liuli_event.key == #key { match __liuli_event.kind { #(#arms)* _ => {} } })
}
pub fn simple_ident(e: &Expr) -> Option<&Ident> {
    if let Expr::Path(p) = e {
        p.path.get_ident()
    } else {
        None
    }
}

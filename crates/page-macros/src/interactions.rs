//! Group application-level routes by engine hook. Only declared hooks exist in
//! the expansion; focus/text/gesture eligibility uses the same key and guard.
use proc_macro2::TokenStream;
use quote::quote;
use std::collections::BTreeMap;
use syn::{
    Error, Expr, Ident, Pat, Result, Token, braced, parenthesized,
    parse::{Parse, ParseStream},
};

pub struct Declaration(pub TokenStream);

struct Route {
    name: Ident,
    args: Vec<Pat>,
    guard: Option<Expr>,
    value: Expr,
}

impl Parse for Declaration {
    fn parse(input: ParseStream) -> Result<Self> {
        let core = crate::core_path(input)?;
        let model: Ident = input.parse()?;
        let body;
        braced!(body in input);
        let mut groups = BTreeMap::<String, Vec<Route>>::new();
        let mut animations = TokenStream::new();
        let bind = Ident::new("bind", model.span());
        while !body.is_empty() {
            let name: Ident = body.parse()?;
            let args;
            parenthesized!(args in body);
            if name == "animate" {
                let key: Expr = args.parse()?;
                if !args.is_empty() {
                    return Err(args.error("expected one animation key"));
                }
                body.parse::<Token![=>]>()?;
                let animation: Expr = body.parse()?;
                body.parse::<Token![;]>()?;
                animations.extend(quote!(#bind(#key, #animation);));
                continue;
            }
            if name == "animate_with" {
                let delegate: Expr = args.parse()?;
                if !args.is_empty() {
                    return Err(args.error("expected an animation visitor"));
                }
                body.parse::<Token![;]>()?;
                animations.extend(quote!((#delegate)(#bind);));
                continue;
            }
            let args = args
                .parse_terminated(Pat::parse_multi_with_leading_vert, Token![,])?
                .into_iter()
                .collect();
            let guard = if body.peek(Token![if]) {
                body.parse::<Token![if]>()?;
                Some(body.parse()?)
            } else {
                None
            };
            body.parse::<Token![=>]>()?;
            let value = body.parse()?;
            body.parse::<Token![;]>()?;
            groups.entry(name.to_string()).or_default().push(Route {
                name,
                args,
                guard,
                value,
            });
        }
        let mut methods = TokenStream::new();
        if !animations.is_empty() {
            methods.extend(quote! {
                fn animations(#model: &mut Self::Model, #bind: &mut dyn FnMut(#core::view::Key, &mut dyn #core::animation::Animation)) { #animations }
            });
        }
        let nested = groups
            .keys()
            .any(|name| matches!(name.as_str(), "pre_scroll" | "overscroll" | "scroll_update"));
        if nested {
            methods.extend(quote!(
                const NESTED_SCROLL: bool = true;
            ));
        }
        if groups.contains_key("layout") {
            methods.extend(quote!(
                const ADAPTIVE_LAYOUT: bool = true;
            ));
        }
        let key = quote!(#core::view::Key);
        let now = quote!(#core::time::InstantMs);
        let change = quote!(#core::view::Change);
        let size = quote!(#core::geometry::Size);
        let mut text_targets = TokenStream::new();
        let has_text_messages = groups.contains_key("text_message");
        for (name, routes) in groups {
            let msg = quote!(Option<Self::Msg>);
            let none = quote!(None);
            let unchanged = quote!(#change::Unchanged);
            // (hook, arguments, result, fallback, mutable model)
            let (method, types, result, fallback, mutable) = match name.as_str() {
                "pointer" => (
                    "on_pointer",
                    vec![key.clone(), quote!(#core::input::PointerEvent)],
                    msg,
                    none,
                    false,
                ),
                "transform" => (
                    "on_transform",
                    vec![key.clone(), quote!(#core::input::TransformGesture)],
                    msg,
                    none,
                    false,
                ),
                "scroll" => (
                    "on_scroll",
                    vec![key.clone(), quote!(i32)],
                    msg,
                    none,
                    false,
                ),
                "back" => ("local_back", vec![quote!(Option<#key>)], msg, none, false),
                "action" => (
                    "on_action",
                    vec![quote!(#core::input::UiAction)],
                    msg,
                    none,
                    false,
                ),
                "tab_key" => (
                    "is_tab_key",
                    vec![key.clone()],
                    quote!(bool),
                    quote!(false),
                    false,
                ),
                "paint_only" => (
                    "animation_paints_only",
                    vec![key.clone()],
                    quote!(bool),
                    quote!(false),
                    false,
                ),
                "animation_change" => (
                    "animation_change",
                    vec![key.clone()],
                    change.clone(),
                    quote!(#change::View),
                    false,
                ),
                "text" => (
                    "update_text",
                    vec![
                        key.clone(),
                        quote!(#core::input::TextInput<'_>),
                        now.clone(),
                    ],
                    quote!(Option<#change>),
                    if has_text_messages {
                        quote!(Self::on_text(#model, __arg0, __arg1).map(|msg| Self::update(#model, msg, __arg2)))
                    } else {
                        none
                    },
                    true,
                ),
                "text_message" => (
                    "on_text",
                    vec![key.clone(), quote!(#core::input::TextInput<'_>)],
                    msg,
                    none,
                    false,
                ),
                "text_target" => (
                    "text_target_for_focus",
                    vec![key.clone()],
                    key.clone(),
                    quote!(__arg0),
                    false,
                ),
                "focus_lost" => (
                    "on_focus_lost",
                    vec![quote!(u8), key.clone(), quote!(Option<#key>), now.clone()],
                    quote!(Option<#change>),
                    none,
                    true,
                ),
                "scroll_controller" => (
                    "scroll_controller",
                    vec![key.clone()],
                    quote!(Option<&mut #core::time::ScrollPhysics>),
                    none,
                    true,
                ),
                "pre_scroll" => (
                    "on_pre_scroll",
                    vec![
                        key.clone(),
                        quote!(i32),
                        quote!(#core::focus::ScrollPhase),
                        now.clone(),
                    ],
                    quote!((i32,#change)),
                    quote!((0,#unchanged)),
                    true,
                ),
                "overscroll" => (
                    "on_overscroll",
                    vec![
                        key.clone(),
                        quote!(i32),
                        quote!(bool),
                        quote!(#core::focus::ScrollPhase),
                        now.clone(),
                    ],
                    change.clone(),
                    unchanged,
                    true,
                ),
                "scroll_update" => (
                    "on_scroll_update",
                    vec![quote!(#core::view::ScrollUpdate), now.clone()],
                    change.clone(),
                    unchanged,
                    true,
                ),
                "deadline" => (
                    "next_deadline",
                    vec![now.clone()],
                    quote!(Option<#now>),
                    none,
                    false,
                ),
                "timer" => (
                    "on_timer",
                    vec![now.clone()],
                    change.clone(),
                    unchanged,
                    true,
                ),
                "layout" => (
                    "resolve_layout",
                    vec![quote!(&mut #core::view::LayoutContext<'_>)],
                    quote!(bool),
                    quote!(false),
                    true,
                ),
                "layout_committed" => ("layout_committed", vec![], quote!(()), quote!(()), true),
                "page_id" => ("page_id", vec![], quote!(u8), quote!(0), false),
                "current_page" => (
                    "current_page",
                    vec![],
                    quote!(#core::view::PageToken),
                    quote!(#core::view::PageToken::from_page_id(Self::page_id(#model))),
                    false,
                ),
                "transition" => (
                    "transition",
                    vec![],
                    quote!(Option<#core::view::ActiveTransition>),
                    none,
                    false,
                ),
                "build_page" => (
                    "build_page",
                    vec![
                        quote!(#core::view::PageToken),
                        quote!(&mut #core::view::ViewBuilder<'_>),
                    ],
                    quote!(Option<Result<(), #core::capacity::BuildError>>),
                    none,
                    false,
                ),
                "page_restore" => (
                    "page_restore",
                    vec![quote!(u8)],
                    quote!(#core::view::PageRestore),
                    quote!(Default::default()),
                    false,
                ),
                "page_committed" => (
                    "on_page_committed",
                    vec![
                        quote!(u8),
                        quote!(Option<#key>),
                        quote!(Option<#key>),
                        quote!(i32),
                    ],
                    quote!(()),
                    quote!(()),
                    true,
                ),
                "paint" => (
                    "paint_model",
                    vec![
                        key.clone(),
                        quote!(&#core::view::StoredProps),
                        quote!(&mut #core::paint::WidgetCanvas<'_>),
                    ],
                    quote!(Result<(), #core::capacity::BuildError>),
                    quote!(Ok(())),
                    false,
                ),
                "paint_override" => (
                    "paint_override",
                    vec![
                        key.clone(),
                        quote!(#core::view::NodeKind),
                        quote!(&#core::view::StoredProps),
                        quote!(#core::paint::PaintState),
                        quote!(&mut #core::paint::WidgetCanvas<'_>),
                    ],
                    quote!(Result<#core::paint::PaintOverride, #core::capacity::BuildError>),
                    quote!(Ok(#core::paint::PaintOverride::Default)),
                    false,
                ),
                "measure" => (
                    "measure_custom",
                    vec![
                        key.clone(),
                        quote!(#core::view::FontId),
                        size.clone(),
                        quote!(#core::part_style::PartMetrics),
                    ],
                    size.clone(),
                    quote!(#size::zero()),
                    false,
                ),
                "layout_custom" => (
                    "layout_custom",
                    vec![
                        key.clone(),
                        quote!(&[#size]),
                        size.clone(),
                        quote!(&mut [#core::geometry::Rect]),
                    ],
                    size.clone(),
                    quote!(#size::zero()),
                    false,
                ),
                "sources" => (
                    "custom_view_sources",
                    vec![key.clone()],
                    quote!(u32),
                    quote!(u32::MAX),
                    false,
                ),
                _ => {
                    return Err(Error::new(
                        routes[0].name.span(),
                        "unknown page interaction",
                    ));
                }
            };
            let method = Ident::new(method, model.span());
            let names = (0..types.len())
                .map(|i| quote::format_ident!("__arg{i}"))
                .collect::<Vec<_>>();
            let mut arms = TokenStream::new();
            let mut accepts = TokenStream::new();
            for route in routes {
                let pats = route.args;
                if pats.len() != types.len() {
                    return Err(Error::new(
                        route.name.span(),
                        format!("expected {} arguments", types.len()),
                    ));
                }
                let guard = route.guard.map(|g| quote!(if #g));
                let value = route.value;
                arms.extend(quote!((#(#pats,)*) #guard => #value,));
                if matches!(name.as_str(), "text" | "text_message" | "transform") {
                    let pat = &pats[0];
                    accepts.extend(quote!(#pat #guard => true,));
                }
            }
            let mutable = mutable.then(|| quote!(mut));
            let receiver =
                (!matches!(name.as_str(), "tab_key" | "paint_only" | "animation_change"))
                    .then(|| quote!(#model: & #mutable Self::Model,));
            methods.extend(quote! {
                #[allow(unused_variables, unreachable_patterns)]
                fn #method(#receiver #(#names: #types),*) -> #result {
                    match (#(#names,)*) { #arms _ => #fallback }
                }
            });
            if name == "transform" {
                methods.extend(quote! {
                    #[allow(unused_variables, unreachable_patterns)]
                    fn accepts_transform(#model: &Self::Model, key: #key) -> bool {
                        match key { #accepts _ => false }
                    }
                });
            } else {
                text_targets.extend(accepts);
            }
        }
        if !text_targets.is_empty() {
            methods.extend(quote! {
                #[allow(unused_variables, unreachable_patterns)]
                fn accepts_text(#model: &Self::Model, key: #key) -> bool {
                    match key { #text_targets _ => false }
                }
            });
        }
        Ok(Self(methods))
    }
}

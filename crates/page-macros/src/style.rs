//! Lower page-owned appearance into the same typed parts used by Rust controls.
use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use std::collections::BTreeMap;
use syn::{Error, Expr, Ident, LitInt, Result, Token, braced, parse::ParseStream};

#[derive(Default)]
struct Layer {
    parts: BTreeMap<Ident, BTreeMap<Ident, Expr>>,
    transition: Option<Directions>,
}

type Timing = Option<(u16, Ident)>; // None explicitly requests the theme.
#[derive(Default)]
struct Directions {
    enter: Option<Timing>,
    exit: Option<Timing>,
}

fn timing(input: ParseStream) -> Result<Timing> {
    if input.peek(Ident) {
        let id: Ident = input.parse()?;
        if id == "theme" {
            return Ok(None);
        }
        return Err(Error::new(
            id.span(),
            "expected `theme` or a duration such as `160ms EaseOutCubic`",
        ));
    }
    let ms: LitInt = input.parse()?;
    if ms.suffix() != "ms" {
        return Err(Error::new(
            ms.span(),
            "write the duration in milliseconds, e.g. `160ms`",
        ));
    }
    Ok(Some((ms.base10_parse()?, input.parse()?)))
}

impl Layer {
    fn item(&mut self, input: ParseStream, state: Option<&Ident>) -> Result<bool> {
        if !input.peek(Ident) {
            return Ok(false);
        }
        if input.peek2(Token![.]) {
            let part: Ident = input.parse()?;
            input.parse::<Token![.]>()?;
            let prop: Ident = input.parse()?;
            let role = part.to_string();
            let name = prop.to_string();
            let paint = match name.as_str() {
                "color" => true,
                "border" => matches!(
                    role.as_str(),
                    "background" | "track" | "indicator" | "knob" | "focus_ring"
                ),
                "fill" | "radius" => {
                    matches!(role.as_str(), "background" | "track" | "indicator" | "knob")
                }
                "corners" => role == "background",
                _ => false,
            };
            let geometry = match role.as_str() {
                "knob" => matches!(name.as_str(), "size" | "diameter"),
                "track" => matches!(name.as_str(), "thickness" | "hidden"),
                "indicator" => matches!(name.as_str(), "layout" | "motion" | "inset"),
                "icon" => matches!(
                    name.as_str(),
                    "size" | "gap" | "min_width" | "position" | "painter"
                ),
                "line" => name == "thickness",
                _ => false,
            };
            if !paint && (!geometry || state.is_some()) {
                return Err(Error::new(
                    prop.span(),
                    if geometry {
                        "state styles change paint; declare geometry outside `state`"
                    } else {
                        "unsupported property for this part"
                    },
                ));
            }
            input.parse::<Token![:]>()?;
            let value = input.parse()?;
            input.parse::<Token![;]>()?;
            let properties = self.parts.entry(part).or_default();
            if prop == "color" && properties.keys().any(|key| key == "fill")
                || prop == "fill" && properties.keys().any(|key| key == "color")
            {
                return Err(Error::new(
                    prop.span(),
                    "choose color or fill for this part",
                ));
            }
            if properties.insert(prop.clone(), value).is_some() {
                return Err(Error::new(prop.span(), "duplicate part property"));
            }
            return Ok(true);
        }
        if !input.peek2(Token![:]) || input.fork().parse::<Ident>()? != "transition" {
            return Ok(false);
        }
        let id: Ident = input.parse()?;
        if self.transition.is_some() {
            return Err(Error::new(id.span(), "duplicate transition"));
        }
        if state
            .is_some_and(|s| !matches!(s.to_string().as_str(), "checked" | "pressed" | "focused"))
        {
            return Err(Error::new(
                id.span(),
                "this visual state has no animation channel",
            ));
        }
        input.parse::<Token![:]>()?;
        let mut directions = Directions::default();
        if input.peek(syn::token::Brace) {
            if state.is_none() {
                return Err(input.error("enter and exit belong in a state block"));
            }
            let body;
            braced!(body in input);
            if body.is_empty() {
                return Err(body.error("expected `enter:` or `exit:`"));
            }
            while !body.is_empty() {
                let direction: Ident = body.parse()?;
                let target = match direction.to_string().as_str() {
                    "enter" => &mut directions.enter,
                    "exit" => &mut directions.exit,
                    _ => return Err(Error::new(direction.span(), "expected `enter` or `exit`")),
                };
                body.parse::<Token![:]>()?;
                if target.replace(timing(&body)?).is_some() {
                    return Err(Error::new(direction.span(), "duplicate direction"));
                }
                body.parse::<Token![;]>()?;
            }
        } else {
            let value = timing(input)?;
            directions.enter = Some(value.clone());
            directions.exit = Some(value);
        }
        input.parse::<Token![;]>()?;
        self.transition = Some(directions);
        Ok(true)
    }
}

#[derive(Default)]
pub struct ControlStyle {
    base: Layer,
    states: BTreeMap<Ident, Layer>,
}

impl ControlStyle {
    pub fn parse_item(&mut self, input: ParseStream) -> Result<bool> {
        if !(input.peek(Ident) && input.peek2(Ident) && input.fork().parse::<Ident>()? == "state") {
            return self.base.item(input, None);
        }
        input.parse::<Ident>()?;
        let state: Ident = input.parse()?;
        match state.to_string().as_str() {
            "pressed" | "checked" | "focused" | "disabled" | "editing" | "hovered" => {}
            "value" => {
                return Err(Error::new(
                    state.span(),
                    "`value` is a numeric property; put its transition on the control",
                ));
            }
            _ => return Err(Error::new(state.span(), "unknown visual state")),
        }
        let body;
        braced!(body in input);
        let mut layer = Layer::default();
        while !body.is_empty() {
            if !layer.item(&body, Some(&state))? {
                return Err(body.error("expected a part.property or transition in this state"));
            }
        }
        if self.states.insert(state.clone(), layer).is_some() {
            return Err(Error::new(state.span(), "duplicate state block"));
        }
        Ok(true)
    }

    pub fn lower(
        self,
        core: &TokenStream,
        kind: &Ident,
        provider: Option<&syn::Path>,
        props: &mut Vec<(Ident, Expr)>,
    ) -> Result<()> {
        let part_style = quote!(#core::part_style::PartStyle::new());
        let mut parts = BTreeMap::<&Ident, TokenStream>::new();
        for (state, layer) in
            std::iter::once((None, &self.base)).chain(self.states.iter().map(|(s, l)| (Some(s), l)))
        {
            for (part, fields) in &layer.parts {
                let mut style = part_style.clone();
                for (prop, expr) in fields {
                    let method = if prop == "color" {
                        format_ident!("solid")
                    } else {
                        prop.clone()
                    };
                    if prop == "border" || prop == "size" {
                        let Expr::Tuple(tuple) = expr else {
                            return Err(Error::new(prop.span(), "expected a pair"));
                        };
                        let args = &tuple.elems;
                        style.extend(quote!(.#method(#args)));
                    } else {
                        style.extend(quote!(.#method(#expr)));
                    }
                }
                let target = parts.entry(part).or_insert_with(|| part_style.clone());
                if let Some(state) = state {
                    let flag = format_ident!("{}", state.to_string().to_uppercase());
                    target.extend(quote!(.on(#core::part_style::VisualState::#flag, #style)));
                } else {
                    *target = style;
                }
            }
        }
        if !parts.is_empty() {
            let mut methods = TokenStream::new();
            for (part, style) in parts {
                methods.extend(quote!(.#part(#style)));
            }
            let value = if let Some(i) = props.iter().position(|(p, _)| p == "parts") {
                let base = props.remove(i).1;
                quote!((#base)#methods)
            } else if let Some(path) = provider {
                quote!(#path::parts()#methods)
            } else {
                let marker = crate::native::parts_marker(core, kind).ok_or_else(|| {
                    Error::new(kind.span(), "this native node does not expose named parts")
                })?;
                quote!(#marker::parts()#methods)
            };
            props.push((format_ident!("parts"), syn::parse2(value)?));
        }
        let default = self.base.transition.as_ref().and_then(|d| d.enter.as_ref());
        let encode = |value: Option<&Timing>| match value.and_then(Option::as_ref) {
            Some((ms, easing)) => quote!(Some((#ms, #core::time::Easing::#easing))),
            None => quote!(None),
        };
        let mut rules = Vec::new();
        for (state, layer) in &self.states {
            let morphs_body = layer.parts.iter().any(|(part, fields)| {
                part == "background" && fields.keys().any(|p| p == "radius" || p == "corners")
            });
            if layer.transition.is_none()
                && default.is_none()
                && (provider.is_some() || !layer.parts.is_empty() && !morphs_body)
            {
                continue;
            }
            let variant = match state.to_string().as_str() {
                "checked" => "Checked",
                "pressed" => "Pressed",
                "focused" => "Focused",
                _ => continue,
            };
            let state = format_ident!("{variant}");
            let dir = layer.transition.as_ref();
            let enter = encode(dir.and_then(|d| d.enter.as_ref()).or(default));
            let exit = encode(dir.and_then(|d| d.exit.as_ref()).or(default));
            rules.push(quote!(#core::view::StateTransition { state: #core::view::MotionState::#state, enter: #enter, exit: #exit }));
        }
        if default.is_some() || !rules.is_empty() {
            if let Some((name, _)) = props.iter().find(|(p, _)| {
                matches!(
                    p.to_string().as_str(),
                    "transitions"
                        | "state_motion"
                        | "state_motion_channels"
                        | "motion_state"
                        | "motion_ms"
                        | "motion_curve"
                        | "state_motion_mask"
                        | "anim_easing"
                )
            }) {
                return Err(Error::new(
                    name.span(),
                    "choose declarative transitions or explicit motion settings",
                ));
            }
            let default = encode(default);
            props.push((format_ident!("transitions"), syn::parse_quote!(&#core::view::Transitions { default: #default, states: &[#(#rules),*] })));
        }
        Ok(())
    }
}

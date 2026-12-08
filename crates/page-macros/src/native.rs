//! Native properties beyond the small typed Props builders. Both page backends
//! use the same PageNode (including its output ownership and theme overrides).
use crate::{
    bindings,
    emit::{Compiler, simple_ident},
    syntax::Node,
};
use proc_macro2::TokenStream as Tokens;
use quote::{format_ident, quote};
use syn::{Error, Expr, Ident, Lit, RangeLimits, Result};

pub fn fields(c: &Compiler<'_>, value: &Expr) -> Vec<Ident> {
    if c.page.inputs.is_none() {
        return Vec::new();
    }
    bindings::reads(value)
        .into_iter()
        .filter(|v| !c.indices.contains(v))
        .collect()
}

pub fn extension(c: &Compiler<'_>, n: &Node, prop: &Ident, value: &Expr) -> bool {
    if prop == "value"
        && (n.kind == "Slider" || n.kind == "ProgressBar")
        && n.props.contains_key("parts")
        && !fields(c, value).is_empty()
    {
        return true;
    }
    if n.kind == "Slider"
        && (prop == "track"
            || prop == "text"
            || prop == "font"
            || prop == "value"
                && (n.props.contains_key("track") || n.props.contains_key("text"))
                && !fields(c, value).is_empty())
    {
        return true;
    }
    match prop.to_string().as_str() {
        "checked" => !fields(c, value).is_empty(),
        "size"
        | "output"
        | "outputs"
        | "widget"
        | "samples"
        | "geometry"
        | "style_source"
        | "scroll_policy"
        | "focus_scope"
        | "overlay_policy"
        | "overlay_color"
        | "overlay_alpha"
        | "press_feedback"
        | "paint_mode"
        | "letter_spacing"
        | "line_spacing"
        | "underline"
        | "strikethrough"
        | "text_gamma"
        | "subpixel"
        | "pointer_capture"
        | "toggle"
        | "editable"
        | "segments"
        | "nav_2d"
        | "stay_editing_on_activate"
        | "active_segment"
        | "reduced_motion"
        | "mirror_rtl_actions"
        | "ranged_value"
        | "unbounded_clip"
        | "state_motion"
        | "transitions"
        | "state_motion_channels"
        | "repeatable"
        | "swipeable"
        | "long_press"
        | "initial_scroll_offset"
        | "border_color"
        | "border_width"
        | "focus_color"
        | "layout_dir"
        | "scroll"
        | "min"
        | "max"
        | "motion_state"
        | "motion_ms"
        | "motion_curve"
        | "state_motion_mask"
        | "anim_easing"
        | "series" => true,
        _ => false,
    }
}

pub fn parts_marker(core: &Tokens, name: &Ident) -> Option<Tokens> {
    Some(match name.to_string().as_str() {
        "Slider" | "Label" | "Button" | "Column" | "Root" => quote!(#core::props::#name),
        "Row" | "ProgressBar" | "Tab" | "Toggle" | "Sparkline" => quote!(#core::part_style::#name),
        _ => return None,
    })
}

pub fn length(core: &Tokens, value: &Expr) -> Tokens {
    match value {
        Expr::Path(p) if p.path.is_ident("Fill") => quote!(#core::view::Length::Fill(1)),
        Expr::Path(p) if p.path.is_ident("Content") => quote!(#core::view::Length::Content),
        Expr::Call(c) if simple_ident(&c.func).is_some_and(|id| id == "Px" || id == "Fill") => {
            quote!(#core::view::Length::#c)
        }
        _ => quote!(#value),
    }
}

pub fn range(n: &Node) -> Result<Tokens> {
    let bounds = if let Some((_, range)) = n.props.get("range") {
        if let Expr::Range(r) = range
            && matches!(r.limits, RangeLimits::Closed(_))
            && let (Some(min), Some(max)) = (&r.start, &r.end)
        {
            quote!(#min,#max)
        } else {
            return Err(Error::new_spanned(range, "expected min..=max"));
        }
    } else {
        quote!(0, 100)
    };
    let step = n
        .props
        .get("step")
        .map(|(_, v)| quote!(#v))
        .unwrap_or(quote!(1));
    Ok(quote!(.range(#bounds,#step)))
}

/// The center label and the value occupy the same output slot. Repaint them
/// together when either source changes, including when only the label is bound.
fn slider_reading(c: &Compiler<'_>, n: &Node) -> Result<Option<Tokens>> {
    let Some((_, text)) = n.props.get("text") else {
        return Ok(None);
    };
    let (labels, format) = if let Expr::Lit(lit) = text
        && let Lit::Str(s) = &lit.lit
    {
        let labels = bindings::captures(s)?;
        let format = quote!(#s, #(#labels = #labels),*);
        (labels, format)
    } else {
        (fields(c, text), quote!("{}", #text))
    };
    if labels.is_empty() {
        return Ok(None);
    }
    let core = &c.page.core;
    let bound = n
        .props
        .get("value")
        .map(|(_, value)| value)
        .filter(|value| !fields(c, value).is_empty());
    let reads = bound.map(|value| fields(c, value)).unwrap_or_default();
    let mut sources = bindings::sources(c.page, &reads)?;
    for label in labels.iter().filter(|label| !reads.contains(label)) {
        let field = bindings::field(c.page, label)?;
        sources.push(quote!(ref #label = #field));
    }
    let update = bound.map(|v| quote!(.value(#v)));
    Ok(Some(
        quote!(&const { #core::output!(widget(#core::view::NodeKind::Slider),
        [#(#sources),*], #core::output::LeafUpdate::new()#update.text(format_args!(#format))) }),
    ))
}

pub fn finish(c: &Compiler<'_>, n: &Node, node: Tokens, typed: bool) -> Result<Tokens> {
    let core = &c.page.core;
    let name = &n.kind;
    let kind = if name == "Native" {
        let value = &n.props["kind"].1;
        quote!(#value)
    } else {
        quote!(#core::view::NodeKind::#name)
    };
    let mut flags = Vec::new();
    let mut literals = Tokens::new();
    let mut outputs = Tokens::new();
    if let Some((prop, track)) = n.props.get("track") {
        if name != "Slider" {
            return Err(Error::new_spanned(prop, "track is a Slider property"));
        }
        flags.push(format_ident!("GEOMETRY"));
        literals.extend(quote!(*p = (#track).apply(*p);));
    }
    let attach = |p: Tokens| {
        if c.runtime {
            quote!(.try_output(#p)?)
        } else {
            quote!(.with_output(#p))
        }
    };
    let reading = if name == "Slider" {
        slider_reading(c, n)?
    } else {
        None
    };
    if let Some(program) = &reading {
        outputs.extend(attach(quote!(#program)));
    }
    if !typed && let Some((_, input)) = n.props.get("input") {
        literals.extend(quote!(*p = p.input(#input);));
    }
    for (prop, value) in n.props.values() {
        if typed && !extension(c, n, prop, value) {
            continue;
        }
        let key = prop.to_string();
        if reading.is_some() && (key == "text" || key == "value" && !fields(c, value).is_empty()) {
            continue;
        }
        if key == "props" || key == "track" || name == "Native" && key == "kind" {
            continue;
        }
        let names = fields(c, value);
        let sources = bindings::sources(c.page, &names)?;
        let program = match key.as_str() {
            "output" => Some(quote!(#value)),
            "outputs" => {
                let Expr::Array(programs) = value else {
                    return Err(Error::new_spanned(value, "expected [&PROGRAM, ...]"));
                };
                for p in &programs.elems {
                    outputs.extend(attach(quote!(#p)));
                }
                continue;
            }
            "samples" if names.len() == 1 && simple_ident(value).is_some() => {
                let source = bindings::field(c.page, &names[0])?;
                Some(quote!(&const { #core::output::Output::samples_for(#kind, #source) }))
            }
            "samples" => {
                Some(quote!(&const { #core::output!(samples(#kind), [#(#sources),*], #value) }))
            }
            "value"
                if (name == "Slider" || name == "ProgressBar")
                    && n.props.contains_key("parts")
                    && !names.is_empty() =>
            {
                Some(
                    quote!(&const { #core::output!(widget(#kind), [#(#sources),*], #core::output::LeafUpdate::new().value(#value)) }),
                )
            }
            "value" if name == "Slider" && !n.props.contains_key("track") && !names.is_empty() => {
                Some(c.binding(name, prop, value)?)
            }
            "widget" => {
                Some(quote!(&const { #core::output!(widget(#kind), [#(#sources),*], #value) }))
            }
            "text"
                if let Expr::Lit(lit) = value
                    && let Lit::Str(s) = &lit.lit =>
            {
                let text = bindings::text(c.page, &kind, s)?;
                if syn::parse2::<syn::LitStr>(text.clone()).is_ok() {
                    literals.extend(quote!(p.text = #core::view::TextRef::Static(#text);));
                    continue;
                }
                Some(text)
            }
            "value" | "checked" | "fg" | "palette" | "text" if !names.is_empty() => {
                let op = match key.as_str() {
                    "value" if name == "ProgressBar" => quote!(progress),
                    "checked" if name == "Toggle" => quote!(toggle),
                    "fg" => quote!(foreground(#kind)),
                    _ => quote!(#prop(#kind)),
                };
                let expr = if key == "text" {
                    quote!("{}", #value)
                } else {
                    quote!(#value)
                };
                Some(quote!(&const { #core::output!(#op, [#(#sources),*], #expr) }))
            }
            _ => None,
        };
        if let Some(program) = program {
            outputs.extend(attach(program));
            continue;
        }
        let add_flags = match key.as_str() {
            "align_cross" if n.kind == "Label" => "LABEL_ALIGN",
            "width" => "WIDTH",
            "height" => "HEIGHT",
            "size" => "WIDTH HEIGHT",
            "padding" => "PADDING",
            "bg" => "BG",
            "fg" => "FG",
            "accent" => "ACCENT",
            "palette" => "FG BG ACCENT",
            "border" => "BORDER",
            "border_color" => "BORDER_COLOR",
            "border_width" => "BORDER_WIDTH",
            "radius" => "RADIUS",
            "smooth_corners" => "SMOOTH",
            "font" => "FONT",
            "wrap" => "WRAP",
            "ellipsis" => "ELLIPSIS",
            "max_lines" => "MAX_LINES",
            "focus_ring" => "FOCUS",
            "focus_color" => "FOCUS_COLOR",
            "monochrome" => "MONO",
            "geometry" => "GEOMETRY",
            "style_source" => "SOURCE",
            "overlay_color" => "OVERLAY",
            "press_feedback" => "PRESS",
            "text_gamma" => "GAMMA",
            "subpixel" => "SUBPIXEL",
            "line_spacing" => "LINE",
            "letter_spacing" => "LETTER",
            "state_motion" => "MOTION_STATE MOTION_MS MOTION_CURVE EASING",
            "state_motion_channels" => "MOTION_MASK MOTION_MS EASING",
            "motion_state" => "MOTION_STATE",
            "motion_ms" => "MOTION_MS",
            "motion_curve" => "MOTION_CURVE",
            "state_motion_mask" => "MOTION_MASK",
            "anim_easing" => "EASING",
            _ => "",
        };
        flags.extend(add_flags.split_whitespace().map(|s| format_ident!("{s}")));
        let stmt = match key.as_str() {
            "input" => continue,
            "width" | "height" => {
                let v = length(core, value);
                quote!(p.#prop = #v;)
            }
            "size" => {
                if n.props.contains_key("width") || n.props.contains_key("height") {
                    return Err(Error::new_spanned(
                        prop,
                        "choose size or individual dimensions",
                    ));
                }
                let Expr::Tuple(t) = value else {
                    return Err(Error::new_spanned(value, "expected (width, height)"));
                };
                if t.elems.len() != 2 {
                    return Err(Error::new_spanned(value, "expected (width, height)"));
                }
                let w = length(core, &t.elems[0]);
                let h = length(core, &t.elems[1]);
                quote!(*p = p.size(#w,#h);)
            }
            "border" | "focus_ring" | "state_motion_channels" => {
                let Expr::Tuple(t) = value else {
                    return Err(Error::new_spanned(value, "expected a tuple"));
                };
                let args = &t.elems;
                if key == "focus_ring" {
                    quote!((p.focus_color,p.focus_ring) = #value;)
                } else {
                    quote!(*p = p.#prop(#args);)
                }
            }
            "range" | "step" => {
                if key == "step" && n.props.contains_key("range") {
                    continue;
                }
                let range = range(n)?;
                quote!(*p = p #range;)
            }
            "align" => {
                quote!(*p = p.justify(#core::view::Justify::#value).align_cross(#core::view::Align::#value);)
            }
            "palette" => {
                quote!({ let colors: #core::output::Palette = #value; p.fg = colors.foreground; p.bg = colors.background; p.accent = colors.accent; })
            }
            "padding" if matches!(value, Expr::Lit(_)) => {
                quote!(*p = p.padding(#core::view::EdgeInsets::all(#value));)
            }
            "parts" => {
                let Some(marker) = parts_marker(core, name) else {
                    literals.extend(quote!(*p = p.with_parts(#value);));
                    continue;
                };
                quote!({ let parts: #core::part_style::Parts<#marker> = #value; *p = p.with_parts(parts.resolved()); })
            }
            "transitions" => quote!(p.transitions = Some(#value);),
            "tab_layout" if name == "TabBar" => quote!(*p = p.tab_layout(#value);),
            "active_tab" if name == "TabPanel" => quote!(*p = p.active_tab(#value);),
            "bg"
            | "text"
            | "geometry"
            | "dir"
            | "scroll_policy"
            | "initial_scroll_offset"
            | "monochrome"
            | "toggle"
            | "segments"
            | "active_segment"
            | "state_motion"
            | "grid_cols" => {
                quote!(*p = p.#prop(#value);)
            }
            // All remaining native data fields are type checked against NodeProps.
            _ => quote!(p.#prop = #value;),
        };
        literals.extend(stmt);
    }
    if literals.is_empty() {
        Ok(quote!(#node #outputs))
    } else {
        Ok(
            quote!({ let mut __liuli_node = #node; let p = __liuli_node.literals(0 #(| #core::props::Appearance::#flags)*); #literals __liuli_node #outputs }),
        )
    }
}

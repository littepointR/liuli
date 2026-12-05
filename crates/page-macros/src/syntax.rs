use proc_macro2::TokenStream;
use std::collections::BTreeMap;
use syn::{
    Attribute, Error, Expr, ExprRange, Ident, Path, RangeLimits, Result, Token, Visibility, braced,
    parenthesized,
    parse::{Parse, ParseStream},
};

mod kw {
    syn::custom_keyword!(page);
    syn::custom_keyword!(scene);
    syn::custom_keyword!(children);
    syn::custom_keyword!(fragment);
    syn::custom_keyword!(bounded);
    syn::custom_keyword!(variants);
    syn::custom_keyword!(show);
    syn::custom_keyword!(mount);
    syn::custom_keyword!(widget);
    syn::custom_keyword!(include);
    syn::custom_keyword!(bind);
    syn::custom_keyword!(from);
}

pub struct Page {
    pub core: TokenStream,
    pub attrs: Vec<Attribute>,
    pub vis: Visibility,
    pub name: Ident,
    pub inputs: Option<Path>,
    pub theme: Option<Expr>,
    pub root: Node,
    pub scene: bool,
    pub inherited_theme: Option<syn::Type>,
}

impl Page {
    pub fn cfg(&self) -> Vec<&Attribute> {
        self.attrs
            .iter()
            .filter(|attr| attr.path().is_ident("cfg") || attr.path().is_ident("cfg_attr"))
            .collect()
    }
}

pub enum Child {
    Node(Box<Node>),
    Repeat {
        index: Ident,
        end: Box<Expr>,
        children: Vec<Child>,
    },
    Dynamic(Dynamic),
}

pub enum Dynamic {
    Local(Box<syn::Local>),
    Include(Box<Expr>),
    Bind {
        target: Box<Expr>,
        output: Box<Expr>,
    },
    NamedWidget {
        path: Path,
        props: Vec<(Ident, Expr)>,
        action: Option<Box<Expr>>,
    },
    Call {
        call: Box<Expr>,
        action: Option<Box<Expr>>,
    },
    Match {
        value: Box<Expr>,
        samples: Option<Box<Expr>>,
        arms: Vec<(syn::Pat, Vec<Child>)>,
    },
    Branch {
        condition: Box<Expr>,
        yes: Vec<Child>,
        no: Vec<Child>,
    },
    Rows {
        item: Ident,
        items: Box<Expr>,
        limit: Box<Expr>,
        sample: Option<Box<Expr>>,
        children: Vec<Child>,
    },
    Widget {
        component: bool,
        build: Box<Expr>,
        action: Option<Box<Expr>>,
    },
}

pub struct Handler {
    pub variant: Ident,
    pub arg: Option<Ident>,
    pub message: Expr,
}

pub struct Node {
    pub kind: Ident,
    pub key: Option<Expr>,
    pub props: BTreeMap<String, (Ident, Expr)>,
    pub handlers: Vec<Handler>,
    pub children: Vec<Child>,
}

impl Parse for Page {
    fn parse(input: ParseStream) -> Result<Self> {
        let core = super::core_path(input)?;
        let attrs = input.call(Attribute::parse_outer)?;
        let vis = input.parse()?;
        let scene = input.peek(kw::scene) || input.peek(kw::children) || input.peek(kw::fragment);
        let name: Ident = if scene {
            if !attrs.is_empty() || !matches!(vis, Visibility::Inherited) {
                return Err(input.error("a scene is an expression"));
            }
            input.parse()?
        } else {
            input.parse::<kw::page>()?;
            input.parse()?
        };
        let inherited_theme = if scene && name == "fragment" && input.peek(Token![::]) {
            input.parse::<Token![::]>()?;
            input.parse::<Token![<]>()?;
            let ty = input.parse()?;
            input.parse::<Token![>]>()?;
            Some(ty)
        } else {
            None
        };
        let mut root = node(input, Ident::new("Root", name.span()))?;
        let inputs = match root.props.remove("inputs") {
            Some((_, Expr::Path(path))) => Some(path.path),
            Some((_, expr)) => {
                return Err(Error::new_spanned(
                    expr,
                    "expected an output_sources! group",
                ));
            }
            None => None,
        };
        let theme = root.props.remove("theme").map(|(_, expr)| expr);
        Ok(Self {
            core,
            attrs,
            vis,
            name,
            inputs,
            theme,
            root,
            scene,
            inherited_theme,
        })
    }
}

fn paren_expr(input: ParseStream) -> Result<Option<Expr>> {
    if !input.peek(syn::token::Paren) {
        return Ok(None);
    }
    let arg;
    parenthesized!(arg in input);
    let expr = arg.parse()?;
    if !arg.is_empty() {
        return Err(arg.error("expected one key expression"));
    }
    Ok(Some(expr))
}

/// A widget's content callback. Repeated content can recover its callback
/// arguments from the target key, without constructing offscreen rows.
pub struct Slot {
    pub args: Vec<Ident>,
    pub parent_at: usize,
    pub lookup: Option<Expr>,
    pub children: Vec<Child>,
}

impl Parse for Slot {
    fn parse(input: ParseStream) -> Result<Self> {
        let mut args = Vec::new();
        let mut parent_at = None;
        let mut lookup = None;
        if input.peek(Token![|]) {
            input.parse::<Token![|]>()?;
            loop {
                if input.peek(Token![_]) {
                    input.parse::<Token![_]>()?;
                    if parent_at.replace(args.len()).is_some() {
                        return Err(input.error("a slot has one content parent"));
                    }
                } else {
                    args.push(input.parse()?);
                }
                if !input.peek(Token![,]) {
                    break;
                }
                input.parse::<Token![,]>()?;
            }
            input.parse::<Token![|]>()?;
            if input.peek(kw::from) {
                input.parse::<kw::from>()?;
                lookup = Some(input.parse()?);
                input.parse::<Token![;]>()?;
            }
        }
        let mut children = Vec::new();
        while !input.is_empty() {
            children.push(child(input)?);
        }
        Ok(Self {
            args,
            parent_at: parent_at.unwrap_or(0),
            lookup,
            children,
        })
    }
}

fn child(input: ParseStream) -> Result<Child> {
    fn children(input: ParseStream) -> Result<Vec<Child>> {
        let body;
        braced!(body in input);
        let mut result = Vec::new();
        while !body.is_empty() {
            result.push(child(&body)?);
        }
        Ok(result)
    }
    if input.peek(Token![let]) {
        let syn::Stmt::Local(local) = input.parse()? else {
            unreachable!()
        };
        Ok(Child::Dynamic(Dynamic::Local(Box::new(local))))
    } else if input.peek(Token![match]) {
        input.parse::<Token![match]>()?;
        let value = Box::new(Expr::parse_without_eager_brace(input)?);
        let samples = if input.peek(kw::variants) {
            input.parse::<kw::variants>()?;
            Some(Box::new(paren_expr(input)?.ok_or_else(|| {
                input.error("expected variants([sample, ...])")
            })?))
        } else {
            None
        };
        let body;
        braced!(body in input);
        let mut arms = Vec::new();
        while !body.is_empty() {
            let pat = syn::Pat::parse_multi_with_leading_vert(&body)?;
            body.parse::<Token![=>]>()?;
            arms.push((pat, children(&body)?));
            if body.peek(Token![,]) {
                body.parse::<Token![,]>()?;
            }
        }
        if arms.is_empty() {
            return Err(body.error("a page match needs at least one arm"));
        }
        Ok(Child::Dynamic(Dynamic::Match {
            value,
            samples,
            arms,
        }))
    } else if input.peek(Token![if]) {
        input.parse::<Token![if]>()?;
        let condition = Box::new(Expr::parse_without_eager_brace(input)?);
        let yes = children(input)?;
        let no = if input.peek(Token![else]) {
            input.parse::<Token![else]>()?;
            if input.peek(Token![if]) {
                vec![child(input)?]
            } else {
                children(input)?
            }
        } else {
            Vec::new()
        };
        Ok(Child::Dynamic(Dynamic::Branch { condition, yes, no }))
    } else if input.peek(kw::bind) {
        input.parse::<kw::bind>()?;
        let target = input.parse()?;
        input.parse::<Token![=>]>()?;
        let output = input.parse()?;
        input.parse::<Token![;]>()?;
        Ok(Child::Dynamic(Dynamic::Bind { target, output }))
    } else if input.peek(kw::include) {
        input.parse::<kw::include>()?;
        let fragment = input.parse()?;
        input.parse::<Token![;]>()?;
        Ok(Child::Dynamic(Dynamic::Include(fragment)))
    } else if input.peek(kw::show) || input.peek(kw::mount) || input.peek(kw::widget) {
        let component = input.peek(kw::show);
        let call = input.peek(kw::widget);
        input.parse::<Ident>()?;
        let fork = input.fork();
        if call && fork.call(Path::parse_mod_style).is_ok() && fork.peek(syn::token::Brace) {
            let path = input.call(Path::parse_mod_style)?;
            let body;
            braced!(body in input);
            let mut props = Vec::new();
            while !body.is_empty() {
                let name = body.parse()?;
                body.parse::<Token![:]>()?;
                props.push((name, body.parse()?));
                body.parse::<Token![;]>()?;
            }
            let action = if input.peek(Token![=>]) {
                input.parse::<Token![=>]>()?;
                Some(input.parse()?)
            } else {
                None
            };
            input.parse::<Token![;]>()?;
            return Ok(Child::Dynamic(Dynamic::NamedWidget {
                path,
                props,
                action,
            }));
        }
        let build = Box::new(input.parse()?);
        let action = if input.peek(Token![=>]) {
            input.parse::<Token![=>]>()?;
            Some(Box::new(input.parse()?))
        } else {
            None
        };
        input.parse::<Token![;]>()?;
        Ok(Child::Dynamic(if call {
            Dynamic::Call {
                call: build,
                action,
            }
        } else {
            Dynamic::Widget {
                component,
                build,
                action,
            }
        }))
    } else if input.peek(Token![for]) {
        input.parse::<Token![for]>()?;
        let index = input.parse()?;
        input.parse::<Token![in]>()?;
        let range = Expr::parse_without_eager_brace(input)?;
        if input.peek(kw::bounded) {
            input.parse::<kw::bounded>()?;
            let args;
            parenthesized!(args in input);
            let limit = args.parse()?;
            let sample = if args.is_empty() {
                None
            } else {
                args.parse::<Token![,]>()?;
                Some(Box::new(args.parse()?))
            };
            if !args.is_empty() {
                return Err(args.error("expected bounded(MAX, sample_at)"));
            }
            return Ok(Child::Dynamic(Dynamic::Rows {
                item: index,
                items: Box::new(range),
                limit: Box::new(limit),
                sample,
                children: children(input)?,
            }));
        }
        let Expr::Range(ExprRange {
            ref start,
            end: Some(ref end),
            limits: RangeLimits::HalfOpen(_),
            ..
        }) = range
        else {
            return Err(Error::new_spanned(
                range,
                "expected a constant range 0..COUNT",
            ));
        };
        if !matches!(start.as_deref(), Some(Expr::Lit(lit)) if matches!(&lit.lit, syn::Lit::Int(i) if i.base10_digits() == "0"))
        {
            return Err(Error::new_spanned(
                range,
                "fixed-page repeats start at zero",
            ));
        }
        Ok(Child::Repeat {
            index,
            end: end.clone(),
            children: children(input)?,
        })
    } else {
        let kind: Ident = input.parse()?;
        if !is_container(&kind)
            && !matches!(
                kind.to_string().as_str(),
                "Button"
                    | "Label"
                    | "Slider"
                    | "Toggle"
                    | "ProgressBar"
                    | "Sparkline"
                    | "Tab"
                    | "Custom"
            )
            || kind == "Root"
        {
            return Err(Error::new(
                kind.span(),
                "expected a native control or container; use `show` or `mount` for a composite widget",
            ));
        }
        Ok(Child::Node(Box::new(node(input, kind)?)))
    }
}

pub fn is_container(kind: &Ident) -> bool {
    matches!(
        kind.to_string().as_str(),
        "Root"
            | "Column"
            | "Row"
            | "Wrap"
            | "Stack"
            | "ScrollX"
            | "ScrollY"
            | "Modal"
            | "Grid"
            | "TabBar"
            | "TabPanel"
            | "CustomContainer"
            | "Native"
    )
}

fn node(input: ParseStream, kind: Ident) -> Result<Node> {
    let key = paren_expr(input)?;
    let body;
    braced!(body in input);
    let mut node = Node {
        kind,
        key,
        props: BTreeMap::new(),
        handlers: Vec::new(),
        children: Vec::new(),
    };
    while !body.is_empty() {
        if body.peek(Ident) && body.peek2(Token![:]) {
            let prop: Ident = body.parse()?;
            body.parse::<Token![:]>()?;
            let value = body.parse()?;
            body.parse::<Token![;]>()?;
            if node
                .props
                .insert(prop.to_string(), (prop.clone(), value))
                .is_some()
            {
                return Err(Error::new(prop.span(), "duplicate page property"));
            }
        } else if body.peek(Ident) && {
            let fork = body.fork();
            let name: Ident = fork.parse()?;
            name.to_string().starts_with(char::is_lowercase)
                && (fork.peek(Token![=>]) || fork.peek(syn::token::Paren))
        } {
            let event: Ident = body.parse()?;
            let (variant, takes_arg) = match event.to_string().as_str() {
                "activated" => ("Activate", false),
                "changed" if node.kind != "Button" && node.kind != "Label" => ("SetValue", true),
                "toggled" => ("Toggle", false),
                "dismissed" => ("Dismiss", false),
                "swiped_left" => ("SwipeLeft", false),
                "swiped_right" => ("SwipeRight", false),
                "long_pressed" => ("LongPress", false),
                "adjusted" => ("Adjust", true),
                "navigated" => ("Nav", true),
                _ => {
                    return Err(Error::new(
                        event.span(),
                        "event is not supported by this control",
                    ));
                }
            };
            let arg = if takes_arg {
                let arg;
                parenthesized!(arg in body);
                let name = arg.parse()?;
                if !arg.is_empty() {
                    return Err(arg.error("expected one event argument"));
                }
                Some(name)
            } else {
                None
            };
            body.parse::<Token![=>]>()?;
            let message = body.parse()?;
            body.parse::<Token![;]>()?;
            let variant = Ident::new(variant, event.span());
            if node.handlers.iter().any(|h| h.variant == variant) {
                return Err(Error::new(event.span(), "duplicate event handler"));
            }
            node.handlers.push(Handler {
                variant,
                arg,
                message,
            });
        } else if is_container(&node.kind) {
            node.children.push(child(&body)?);
        } else {
            return Err(Error::new(
                body.span(),
                "a leaf control cannot contain children",
            ));
        }
    }
    if !node.props.contains_key("input") {
        for h in &node.handlers {
            let flag = match h.variant.to_string().as_str() {
                "LongPress" => "long_press",
                "SwipeLeft" | "SwipeRight" => "swipeable",
                "Toggle" if node.kind != "Toggle" => "toggle",
                "Nav" => "nav_2d",
                _ => continue,
            };
            node.props
                .entry(flag.to_owned())
                .or_insert_with(|| (Ident::new(flag, h.variant.span()), syn::parse_quote!(true)));
        }
    }
    Ok(node)
}

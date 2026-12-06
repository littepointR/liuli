use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use std::collections::BTreeMap;
use syn::{
    Error, Expr, FnArg, Ident, ItemFn, Pat, Path, Result, Token, braced, bracketed,
    parse::{Parse, ParseStream},
};

pub fn declaration(attr: TokenStream, function: ItemFn) -> Result<TokenStream> {
    // A themed parent can be constructed by the provider without the page
    // compiler depending on the widgets crate (or its Cargo dependency name).
    use syn::parse::Parser;
    let options =
        syn::punctuated::Punctuated::<syn::Meta, Token![,]>::parse_terminated.parse2(attr)?;
    let mut adapter = None;
    let mut explicit_key = false;
    let mut component = false;
    let mut alias = None;
    for option in options {
        if let syn::Meta::NameValue(n) = &option
            && n.path.is_ident("name")
            && let Expr::Path(p) = &n.value
            && let Some(id) = p.path.get_ident()
        {
            if !id.to_string().starts_with(char::is_uppercase)
                || alias.replace(id.clone()).is_some()
            {
                return Err(Error::new_spanned(
                    id,
                    "expected one uppercase control name",
                ));
            }
            continue;
        }
        let syn::Meta::Path(path) = option else {
            return Err(Error::new_spanned(
                option,
                "expected a control name, parent adapter or component",
            ));
        };
        if path.is_ident("explicit_key") {
            if explicit_key {
                return Err(Error::new_spanned(path, "duplicate explicit_key option"));
            }
            explicit_key = true;
        } else if path.is_ident("component") {
            if component {
                return Err(Error::new_spanned(path, "duplicate component option"));
            }
            component = true;
        } else if path.leading_colon.is_some() && adapter.is_none() {
            adapter = Some(quote!(#path));
        } else if adapter.is_none() {
            adapter = Some(quote!($crate::#path));
        } else {
            return Err(Error::new_spanned(path, "expected one parent adapter"));
        }
    }
    let name = &function.sig.ident;
    let visibility = &function.vis;
    let export = matches!(visibility, syn::Visibility::Public(_)).then(|| quote!(#[macro_export]));
    let schema = format_ident!("__liuli_widget_{}", name);
    let parent = if component {
        if adapter.is_some() {
            return Err(Error::new_spanned(
                name,
                "a component factory has no parent adapter",
            ));
        }
        None
    } else {
        if function.sig.inputs.is_empty() {
            return Err(Error::new_spanned(
                name,
                "expected a parent argument, or a component factory",
            ));
        }
        Some(function.sig.inputs.iter().position(is_parent).unwrap_or(0))
    };
    let mut fields = Vec::new();
    let mut optional = Vec::new();
    let mut text = Vec::new();
    let mut slots = Vec::new();
    for (i, arg) in function.sig.inputs.iter().enumerate() {
        let FnArg::Typed(arg) = arg else {
            return Err(Error::new_spanned(arg, "expected a free widget builder"));
        };
        if Some(i) == parent {
            continue;
        }
        let Pat::Ident(pat) = &*arg.pat else {
            return Err(Error::new_spanned(arg, "widget arguments need names"));
        };
        fields.push(&pat.ident);
        if let Some(inner) = option_inner(&arg.ty) {
            optional.push(&pat.ident);
            if is_text_ref(inner) {
                text.push(&pat.ident);
            }
        } else if is_text_ref(&arg.ty) {
            text.push(&pat.ident);
        }
        if let syn::Type::ImplTrait(t) = &*arg.ty
            && t.bounds.iter().any(|b| matches!(b, syn::TypeParamBound::Trait(t)
                if t.path.segments.last().is_some_and(|s| matches!(s.ident.to_string().as_str(), "Fn" | "FnMut" | "FnOnce"))))
        {
            slots.push(&pat.ident);
        }
    }
    let alias = alias.map(|id| quote!(#visibility use #name as #id;));
    Ok(quote! {
        #function
        #[doc(hidden)]
        #export
        macro_rules! #schema {
            #((@block #slots [$slot:expr] [$expr:expr]) => { $slot };)*
            (@block $field:ident [$slot:expr] [$expr:expr]) => { $expr };
            ([$($emit:tt)*] $($args:tt)*) => { $($emit)*!([#adapter] [#parent] #explicit_key [#(#fields),*] [#(#optional),*] [#(#text),*] $($args)*) };
        }
        #[doc(hidden)]
        #visibility use #schema as #name;
        #alias
    })
}

fn is_text_ref(ty: &syn::Type) -> bool {
    let syn::Type::Path(ty) = ty else {
        return false;
    };
    ty.path
        .segments
        .last()
        .is_some_and(|s| s.ident == "TextRef")
}

fn option_inner(ty: &syn::Type) -> Option<&syn::Type> {
    let syn::Type::Path(ty) = ty else {
        return None;
    };
    let seg = ty.path.segments.last()?;
    if seg.ident != "Option" {
        return None;
    }
    let syn::PathArguments::AngleBracketed(args) = &seg.arguments else {
        return None;
    };
    match args.args.first()? {
        syn::GenericArgument::Type(inner) => Some(inner),
        _ => None,
    }
}

fn is_into_call(expr: &Expr) -> bool {
    matches!(expr, Expr::MethodCall(m) if m.method == "into" && m.args.is_empty())
}

fn is_parent(arg: &FnArg) -> bool {
    let FnArg::Typed(arg) = arg else { return false };
    let syn::Type::Reference(reference) = &*arg.ty else {
        return false;
    };
    let syn::Type::Path(ty) = &*reference.elem else {
        return false;
    };
    reference.mutability.is_some()
        && ty
            .path
            .segments
            .last()
            .is_some_and(|s| s.ident == "Children" || s.ident == "ThemedUi")
}

pub struct Call(pub TokenStream);

impl Parse for Call {
    fn parse(input: ParseStream) -> Result<Self> {
        let adapter;
        bracketed!(adapter in input);
        let adapter: Option<Path> = if adapter.is_empty() {
            None
        } else {
            Some(adapter.parse()?)
        };
        let position;
        bracketed!(position in input);
        let position = position
            .parse::<Option<syn::LitInt>>()?
            .map(|n| n.base10_parse::<usize>())
            .transpose()?;
        let explicit_key: syn::LitBool = input.parse()?;
        let schema;
        bracketed!(schema in input);
        let names = schema.parse_terminated(Ident::parse, Token![,])?;
        let optional = if input.peek(syn::token::Bracket) {
            let group;
            bracketed!(group in input);
            group.parse_terminated(Ident::parse, Token![,])?
        } else {
            Default::default()
        };
        let text = if input.peek(syn::token::Bracket) {
            let group;
            bracketed!(group in input);
            group.parse_terminated(Ident::parse, Token![,])?
        } else {
            Default::default()
        };
        let core: Path = if input.peek(syn::token::Bracket) {
            let group;
            bracketed!(group in input);
            group.parse()?
        } else {
            syn::parse_quote!(::liuli::core)
        };
        let path: Path = input.parse()?;
        input.parse::<Token![,]>()?;
        let parent: Expr = input.parse()?;
        input.parse::<Token![,]>()?;
        let theme: Expr = input.parse()?;
        input.parse::<Token![,]>()?;
        let default_key;
        bracketed!(default_key in input);
        let needs_target = default_key.parse::<Option<Token![!]>>()?.is_some();
        if needs_target && !names.iter().any(|id| id == "key") {
            return Err(Error::new_spanned(
                &path,
                "this control routes actions from its parts; supply a decoder after the control",
            ));
        }
        let mut default_key: Option<Expr> = if default_key.is_empty() {
            None
        } else {
            Some(default_key.parse()?)
        };
        if explicit_key.value {
            default_key = None;
        }
        input.parse::<Token![,]>()?;
        let body;
        braced!(body in input);
        let mut fields = BTreeMap::new();
        while !body.is_empty() {
            let name: Ident = body.parse()?;
            body.parse::<Token![:]>()?;
            let value: Expr = body.parse()?;
            body.parse::<Token![;]>()?;
            if fields.insert(name.clone(), value).is_some() {
                return Err(Error::new(name.span(), "duplicate widget property"));
            }
        }
        let parent = if let Some(adapter) = adapter {
            let theme = fields
                .remove(&Ident::new("theme", proc_macro2::Span::call_site()))
                .unwrap_or_else(|| theme.clone());
            syn::parse_quote!(&mut #adapter::new(#parent, #theme))
        } else {
            parent
        };
        let mut args = Vec::new();
        for mut id in names {
            if id == "t" {
                id = Ident::new("theme", id.span());
            }
            let is_opt = optional.iter().any(|field| *field == id);
            let is_text = text.iter().any(|field| *field == id);
            let value = fields
                .remove(&id)
                .map(|value| {
                    if is_opt {
                        if is_text {
                            if matches!(&value, Expr::Path(p) if p.path.is_ident("None")) {
                                syn::parse_quote!(None)
                            } else {
                                syn::parse_quote!(#core::output::IntoOptionalText::into_optional_text(#value))
                            }
                        } else {
                            syn::parse_quote!(::core::option::Option::from(#value))
                        }
                    } else if is_text && !is_into_call(&value) {
                        syn::parse_quote!(::core::convert::Into::into(#value))
                    } else {
                        value
                    }
                })
                .or_else(|| match id.to_string().as_str() {
                    "theme" => Some(theme.clone()),
                    "parts" => Some(syn::parse_quote!(Default::default())),
                    "key" => default_key.take(),
                    _ if is_opt => Some(syn::parse_quote!(None)),
                    _ => None,
                })
                .ok_or_else(|| {
                    Error::new_spanned(&path, format!("missing widget property `{id}`"))
                })?;
            args.push(value);
        }
        if let Some(id) = fields.keys().next() {
            return Err(Error::new(id.span(), "unknown widget property"));
        }
        if let Some(index) = position {
            if index > args.len() {
                return Err(Error::new_spanned(
                    path,
                    "invalid parent position in control declaration",
                ));
            }
            args.insert(index, parent);
            Ok(Self(quote!(#path(#(#args),*))))
        } else {
            Ok(Self(quote!(#parent.show(#path(#(#args),*)))))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn malformed_widget_properties_are_reported_at_expansion() {
        for (fields, diagnostic) in [
            ("", "missing widget property `key`"),
            ("key: A; key: B;", "duplicate widget property"),
            ("key: A; typo: 2;", "unknown widget property"),
        ] {
            let call =
                format!("[] [0] false [key, theme] controls::show, ui, theme, [], {{ {fields} }}");
            let error = syn::parse_str::<Call>(&call).err().unwrap();
            assert_eq!(error.to_string(), diagnostic);
        }
    }

    #[test]
    fn generated_key_requires_a_single_implicit_key_contract() {
        let implicit = "[] [0] false [key] Control, ui, theme, [!AUTO], {}";
        assert!(syn::parse_str::<Call>(implicit).is_ok());
        for (call, diagnostic) in [
            (
                implicit.replace("false", "true"),
                "missing widget property `key`",
            ),
            (
                implicit.replace("[key]", "[keys]"),
                "this control routes actions from its parts",
            ),
        ] {
            let error = syn::parse_str::<Call>(&call).err().unwrap();
            assert!(error.to_string().starts_with(diagnostic));
        }
    }

    #[test]
    fn text_and_optional_text_properties_accept_plain_literals() {
        let call = "[] [0] false [title, subtitle] [subtitle] [title, subtitle] [core_crate] Dialog, ui, theme, [], { title: \"Save\"; subtitle: \"Now\"; }";
        let tokens = syn::parse_str::<Call>(call).unwrap().0.to_string();
        assert!(tokens.contains("Into :: into (\"Save\")"), "{tokens}");
        assert!(
            tokens.contains(
                "core_crate :: output :: IntoOptionalText :: into_optional_text (\"Now\")"
            ),
            "{tokens}"
        );
        let bare_none = "[] [0] false [title, subtitle] [subtitle] [title, subtitle] [core_crate] Dialog, ui, theme, [], { title: \"Save\"; subtitle: None; }";
        let tokens = syn::parse_str::<Call>(bare_none).unwrap().0.to_string();
        assert!(tokens.ends_with(", None)"), "{tokens}");
    }
}

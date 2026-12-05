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
    let adapter = if attr.is_empty() {
        None
    } else {
        let path: Path = syn::parse2(attr)?;
        Some(quote!($crate::#path))
    };
    let name = &function.sig.ident;
    let visibility = &function.vis;
    let schema = format_ident!("__liuli_widget_{}", name);
    let mut fields = Vec::new();
    for arg in function.sig.inputs.iter().skip(1) {
        let FnArg::Typed(arg) = arg else {
            return Err(Error::new_spanned(arg, "expected a free widget builder"));
        };
        let Pat::Ident(pat) = &*arg.pat else {
            return Err(Error::new_spanned(arg, "widget arguments need names"));
        };
        fields.push(&pat.ident);
    }
    Ok(quote! {
        #function
        #[doc(hidden)]
        #[macro_export]
        macro_rules! #schema {
            ([$($emit:tt)*] $($args:tt)*) => { $($emit)*!([#adapter] [#(#fields),*] $($args)*) };
        }
        #[doc(hidden)]
        #visibility use #schema as #name;
    })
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
        let schema;
        bracketed!(schema in input);
        let names = schema.parse_terminated(Ident::parse, Token![,])?;
        let path: Path = input.parse()?;
        input.parse::<Token![,]>()?;
        let parent: Expr = input.parse()?;
        input.parse::<Token![,]>()?;
        let theme: Expr = input.parse()?;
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
        let mut args = vec![parent];
        for mut id in names {
            if id == "t" {
                id = Ident::new("theme", id.span());
            }
            let value = match fields.remove(&id) {
                Some(v) => v,
                None if id == "theme" => theme.clone(),
                None => {
                    return Err(Error::new_spanned(
                        &path,
                        format!("missing widget property `{id}`"),
                    ));
                }
            };
            args.push(value);
        }
        if let Some(id) = fields.keys().next() {
            return Err(Error::new(id.span(), "unknown widget property"));
        }
        Ok(Self(quote!(#path(#(#args),*))))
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
            let call = format!("[] [key, theme] controls::show, ui, theme, {{ {fields} }}");
            let error = syn::parse_str::<Call>(&call).err().unwrap();
            assert_eq!(error.to_string(), diagnostic);
        }
    }
}

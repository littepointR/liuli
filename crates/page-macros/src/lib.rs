//! Compile fixed pages on the host; emitted code only uses liuli-core.
use proc_macro::TokenStream;
use proc_macro2::TokenStream as Tokens;
use quote::{format_ident, quote, quote_spanned};
use std::collections::BTreeMap;
use syn::ext::IdentExt;
use syn::{
    Ident, Result, Token, Visibility, bracketed, parenthesized,
    parse::{Parse, ParseStream},
    parse_macro_input,
};

mod bindings;
mod dynamic;
mod emit;
mod interactions;
mod native;
mod style;
mod syntax;
mod theme;
mod widgets;

/// Publish the names of a widget builder's arguments alongside the function.
/// `name = ControlName` exports a name for page declarations. Builders receive
/// `Children` or `ThemedUi`; `component` publishes a factory returning `Component`
/// with its own capacity contract. No runtime registration is needed.
/// Use `explicit_key` for a builder that derives part keys from `key`.
/// A parent adapter such as `ThemedUi` can be specified alongside it.
#[proc_macro_attribute]
pub fn page_widget(attr: TokenStream, input: TokenStream) -> TokenStream {
    widgets::declaration(attr.into(), parse_macro_input!(input as syn::ItemFn))
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

#[proc_macro]
pub fn widget_call(input: TokenStream) -> TokenStream {
    parse_macro_input!(input as widgets::Call).0.into()
}

#[proc_macro]
pub fn interaction_declaration(input: TokenStream) -> TokenStream {
    parse_macro_input!(input as interactions::Declaration)
        .0
        .into()
}

// `output_sources!` and `fixed_page!` expand independently, including across crates.
// Give the compiler a typed source for each unambiguous member name.
fn field_accessor(name: &Ident) -> Ident {
    format_ident!("__liuli_page_field_{}", name.unraw(), span = name.span())
}
fn member_accessor(name: &Ident) -> Ident {
    format_ident!("__liuli_page_borrow_{}", name.unraw(), span = name.span())
}

fn core_path(input: ParseStream) -> Result<Tokens> {
    let inner;
    bracketed!(inner in input);
    inner.parse()
}

struct Fields(Tokens);
impl Parse for Fields {
    fn parse(input: ParseStream) -> Result<Self> {
        let core = core_path(input)?;
        let vis: Visibility = input.parse()?;
        input.parse::<Token![struct]>()?;
        let group: Ident = input.parse()?;
        input.parse::<Token![for]>()?;
        let model: syn::Type = input.parse()?;
        input.parse::<Token![;]>()?;
        let mut members = BTreeMap::new();
        while !input.is_empty() {
            let member: Ident = input.parse()?;
            let variant: Ident = input.parse()?;
            let ty;
            parenthesized!(ty in input);
            let ty: Tokens = ty.parse()?;
            input.parse::<Token![;]>()?;
            // Multiple projections of one member must be selected explicitly by the caller.
            members
                .entry(member.unraw())
                .and_modify(|v| *v = None)
                .or_insert(Some((member, variant, ty)));
        }
        let impls = members.into_values().filter_map(|entry| {
            let (member, variant, ty) = entry?;
            let accessor = field_accessor(&member);
            let borrow = member_accessor(&member);
            Some(quote_spanned! {member.span()=>
                #[doc(hidden)]
                #vis const #accessor: #core::output::Source<#ty> = Self::#variant.source();
                #[doc(hidden)]
                #[inline]
                #vis fn #borrow(model: &#model) -> &#ty { &model.#member }
            })
        });
        Ok(Self(
            quote!(#[allow(non_upper_case_globals, dead_code)] impl #group { #(#impls)* }),
        ))
    }
}

#[proc_macro]
pub fn field_impls(input: TokenStream) -> TokenStream {
    parse_macro_input!(input as Fields).0.into()
}

#[proc_macro]
pub fn page_declaration(input: TokenStream) -> TokenStream {
    let page = parse_macro_input!(input as syntax::Page);
    if page.scene {
        return syn::Error::new(page.name.span(), "use page! for a scene expression")
            .into_compile_error()
            .into();
    }
    emit::page(&page)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

#[proc_macro]
pub fn dynamic_declaration(input: TokenStream) -> TokenStream {
    let mut page = parse_macro_input!(input as syntax::Page);
    dynamic::page(&mut page)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

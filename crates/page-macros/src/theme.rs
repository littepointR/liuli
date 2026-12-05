use crate::{bindings, syntax::Page};
use proc_macro2::{Literal, TokenStream as Tokens};
use quote::{ToTokens, quote};
use syn::{Block, Expr, Result, Stmt};

pub struct Mount {
    pub state: Tokens,
    pub selection: Tokens,
    pub computed: bool,
    pub build: Tokens,
}

pub fn compile(page: &Page) -> Result<Mount> {
    let core = &page.core;
    let name = &page.name;
    let expr = page.theme.clone().unwrap_or_else(|| syn::parse_quote!(()));
    let fields = if page.inputs.is_some() {
        bindings::reads(&expr)
    } else {
        Vec::new()
    };
    // Keep just the choice in ViewState. Both full mount and incremental
    // comparison use this projection; neither needs to copy a theme.
    let mut presets = Vec::new();
    if let Some(choice) = select(&expr, &mut presets) {
        let sources = bindings::sources(page, &fields)?;
        let (state, project, theme) = match presets.as_slice() {
            [only] => (
                quote!(()),
                quote!({ let _: usize = #choice; }),
                quote!(&(#only)),
            ),
            [first, second] => (
                quote!(bool),
                quote!((#choice) == 0),
                quote!(if *__liuli_choice { &(#first) } else { &(#second) }),
            ),
            many => {
                let state = if many.len() <= 256 {
                    quote!(u8)
                } else {
                    quote!(usize)
                };
                let (last, rest) = many.split_last().expect("a preset selection has a result");
                let tags = (0..rest.len()).map(Literal::usize_unsuffixed);
                (
                    state,
                    choice,
                    quote!(match *__liuli_choice { #(#tags => &(#rest),)* _ => &(#last) }),
                )
            }
        };
        return Ok(Mount {
            state,
            selection: quote!(#core::layout_inputs!([#(#sources),*], #project)),
            computed: false,
            build: quote!(|__liuli_choice, __liuli_values, __liuli_out| #name.mount_themed(__liuli_values, __liuli_out, #theme)),
        });
    }

    // Arbitrary Rust constructors can depend on the values themselves.
    // Keep their existing mount-time semantics; a matching source invalidates them.
    let addresses = fields
        .iter()
        .map(|f| bindings::field(page, f))
        .collect::<Result<Vec<_>>>()?;
    let build = if let (Expr::Path(path), [source]) = (&expr, &addresses[..])
        && path.path.get_ident().is_some()
    {
        quote!(|_, __liuli_values, __liuli_out| #name.mount_themed(__liuli_values, __liuli_out, __liuli_values.page_inputs().borrow(#source)?))
    } else {
        quote!(|_, __liuli_values, __liuli_out| {
            #(let #fields = __liuli_values.page_inputs().get(#addresses)?;)*
            #name.mount_themed(__liuli_values, __liuli_out, &(#expr))
        })
    };
    Ok(Mount {
        state: quote!(()),
        selection: quote!(#core::output::LayoutInputs::new(0u32 #(| #addresses.mask())*, |_| Ok(()))),
        computed: !fields.is_empty(),
        build,
    })
}

/// Replace constant result paths with small tags, retaining Rust's conditions,
/// guards and evaluation order. Only move leaves out of simple expression blocks.
fn select(expr: &Expr, presets: &mut Vec<Tokens>) -> Option<Tokens> {
    fn tail(block: &Block) -> Option<&Expr> {
        match block.stmts.as_slice() {
            [Stmt::Expr(expr, None)] => Some(expr),
            _ => None,
        }
    }
    match expr {
        Expr::If(branch) => {
            let cond = &branch.cond;
            let yes = select(tail(&branch.then_branch)?, presets)?;
            let no = select(&branch.else_branch.as_ref()?.1, presets)?;
            Some(quote!(if #cond { #yes } else { #no }))
        }
        // A cfg-gated arm can refer to a preset that doesn't exist elsewhere.
        // Keep the entire expression at the mount site in that case.
        Expr::Match(branch) if branch.arms.iter().all(|arm| arm.attrs.is_empty()) => {
            let mut branch = branch.clone();
            for arm in &mut branch.arms {
                *arm.body = syn::parse2(select(&arm.body, presets)?).ok()?;
                arm.comma = Some(Default::default());
            }
            (!branch.arms.is_empty()).then(|| quote!(#branch))
        }
        Expr::Block(b) if b.label.is_none() => select(tail(&b.block)?, presets),
        Expr::Paren(p) => select(&p.expr, presets),
        Expr::Group(g) => select(&g.expr, presets),
        Expr::Path(_) if bindings::reads(expr).is_empty() => {
            let path = expr.to_token_stream();
            let key = path.to_string();
            let tag = presets
                .iter()
                .position(|p| p.to_string() == key)
                .unwrap_or_else(|| {
                    presets.push(path);
                    presets.len() - 1
                });
            Some(Literal::usize_unsuffixed(tag).into_token_stream())
        }
        _ => None,
    }
}

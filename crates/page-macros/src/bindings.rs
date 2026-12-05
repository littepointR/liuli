use crate::syntax::Page;
use proc_macro2::TokenStream as Tokens;
use quote::{quote, quote_spanned};
use syn::{
    Error, Expr, Ident, LitStr, PatIdent, Result,
    ext::IdentExt,
    visit::{self, Visit},
    visit_mut::{self, VisitMut},
};

pub fn field(page: &Page, name: &Ident) -> Result<Tokens> {
    let inputs = page
        .inputs
        .as_ref()
        .ok_or_else(|| Error::new(name.span(), "model bindings require `inputs: Group;`"))?;
    let accessor = crate::field_accessor(name);
    Ok(quote_spanned!(name.span()=> #inputs::#accessor))
}

struct FreeNames<F> {
    visit: F,
    locals: Vec<Ident>,
    opaque: bool,
    inspect_macro_arguments: bool,
}

struct PatternBindings<'a>(&'a mut Vec<Ident>);
pub fn pattern_names(pat: &syn::Pat) -> Vec<Ident> {
    let mut names = Vec::new();
    PatternBindings(&mut names).visit_pat(pat);
    names.retain(|id| {
        id.to_string()
            .trim_start_matches('_')
            .starts_with(char::is_lowercase)
    });
    names
}
impl<'ast> Visit<'ast> for PatternBindings<'_> {
    fn visit_pat_ident(&mut self, binding: &'ast PatIdent) {
        self.0.push(binding.ident.clone());
        visit::visit_pat_ident(self, binding);
    }
}
impl<F: FnMut(&Ident) -> Option<Expr>> VisitMut for FreeNames<F> {
    fn visit_arm_mut(&mut self, arm: &mut syn::Arm) {
        let outer = self.locals.len();
        PatternBindings(&mut self.locals).visit_pat(&arm.pat);
        visit_mut::visit_arm_mut(self, arm);
        self.locals.truncate(outer);
    }
    fn visit_expr_closure_mut(&mut self, closure: &mut syn::ExprClosure) {
        let outer = self.locals.len();
        for pat in &closure.inputs {
            PatternBindings(&mut self.locals).visit_pat(pat);
        }
        self.visit_expr_mut(&mut closure.body);
        self.locals.truncate(outer);
    }
    fn visit_block_mut(&mut self, block: &mut syn::Block) {
        let outer = self.locals.len();
        for stmt in &mut block.stmts {
            self.visit_stmt_mut(stmt);
            if let syn::Stmt::Local(local) = stmt {
                PatternBindings(&mut self.locals).visit_pat(&local.pat);
            }
        }
        self.locals.truncate(outer);
    }
    fn visit_expr_for_loop_mut(&mut self, expr: &mut syn::ExprForLoop) {
        self.visit_expr_mut(&mut expr.expr);
        let outer = self.locals.len();
        PatternBindings(&mut self.locals).visit_pat(&expr.pat);
        self.visit_block_mut(&mut expr.body);
        self.locals.truncate(outer);
    }
    fn visit_expr_let_mut(&mut self, expr: &mut syn::ExprLet) {
        self.visit_expr_mut(&mut expr.expr);
        PatternBindings(&mut self.locals).visit_pat(&expr.pat);
    }
    fn visit_expr_if_mut(&mut self, expr: &mut syn::ExprIf) {
        let outer = self.locals.len();
        self.visit_expr_mut(&mut expr.cond);
        self.visit_block_mut(&mut expr.then_branch);
        self.locals.truncate(outer);
        if let Some((_, other)) = &mut expr.else_branch {
            self.visit_expr_mut(other);
        }
    }
    fn visit_expr_while_mut(&mut self, expr: &mut syn::ExprWhile) {
        let outer = self.locals.len();
        self.visit_expr_mut(&mut expr.cond);
        self.visit_block_mut(&mut expr.body);
        self.locals.truncate(outer);
    }
    fn visit_macro_mut(&mut self, mac: &mut syn::Macro) {
        self.opaque = true;
        if self.inspect_macro_arguments {
            self.macro_names(mac.tokens.clone());
        }
    }
    fn visit_field_value_mut(&mut self, field: &mut syn::FieldValue) {
        self.visit_expr_mut(&mut field.expr);
        if field.colon_token.is_none() && !matches!(field.expr, Expr::Path(_)) {
            field.colon_token = Some(Default::default());
        }
    }
    fn visit_expr_mut(&mut self, expr: &mut Expr) {
        if let Some(id) = crate::emit::simple_ident(expr)
            && id
                .unraw()
                .to_string()
                .trim_start_matches('_')
                .starts_with(char::is_lowercase)
            && !self.locals.contains(id)
        {
            if let Some(replacement) = (self.visit)(id) {
                *expr = replacement;
            }
        } else {
            visit_mut::visit_expr_mut(self, expr);
        }
    }
    fn visit_expr_call_mut(&mut self, call: &mut syn::ExprCall) {
        if self.inspect_macro_arguments || !matches!(*call.func, Expr::Path(_)) {
            self.visit_expr_mut(&mut call.func);
        }
        for arg in &mut call.args {
            self.visit_expr_mut(arg);
        }
    }
}

impl<F: FnMut(&Ident) -> Option<Expr>> FreeNames<F> {
    fn macro_names(&mut self, tokens: Tokens) {
        use proc_macro2::TokenTree;
        for token in tokens {
            match token {
                TokenTree::Ident(id) if !self.locals.contains(&id) => {
                    (self.visit)(&id);
                }
                TokenTree::Group(g) => self.macro_names(g.stream()),
                TokenTree::Literal(lit) => {
                    if let Ok(s) = syn::parse2::<LitStr>(quote!(#lit))
                        && let Ok(names) = captures(&s)
                    {
                        for id in names {
                            if !self.locals.contains(&id) {
                                (self.visit)(&id);
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

/// Find locals needed by generated build or dispatch code. Field names and
/// bindings created inside a handler do not reference an outer initializer.
pub fn local_reads(code: &Tokens) -> Result<Vec<Ident>> {
    let mut names = Vec::new();
    if !code.is_empty() {
        let mut block: syn::Block = syn::parse2(quote!({ #code }))?;
        FreeNames {
            visit: |id: &Ident| {
                if !names.contains(id) {
                    names.push(id.clone());
                }
                None
            },
            locals: Vec::new(),
            opaque: false,
            inspect_macro_arguments: true,
        }
        .visit_block_mut(&mut block);
    }
    Ok(names)
}

/// Visit only free value names. Rust functions, local bindings and method names
/// aren't model inputs. Macro arguments are opaque, so a dynamic mount that
/// uses them must conservatively recheck its structure.
pub fn rewrite(expr: &mut Expr, visit: impl FnMut(&Ident) -> Option<Expr>) -> bool {
    let mut names = FreeNames {
        visit,
        locals: Vec::new(),
        opaque: false,
        inspect_macro_arguments: false,
    };
    names.visit_expr_mut(expr);
    names.opaque
}

pub fn reads(expr: &Expr) -> Vec<Ident> {
    dependencies(expr).0
}

pub fn dependencies(expr: &Expr) -> (Vec<Ident>, bool) {
    let mut fields = Vec::new();
    let opaque = rewrite(&mut expr.clone(), |id| {
        if !fields.contains(id) {
            fields.push(id.clone());
        }
        None
    });
    (fields, opaque)
}

pub fn sources(page: &Page, names: &[Ident]) -> Result<Vec<Tokens>> {
    names
        .iter()
        .map(|name| {
            let field = field(page, name)?;
            Ok(quote!(#name = #field))
        })
        .collect()
}

// Rust checks the format spec itself. Only named model fields may be interpolated;
// doubled braces remain literal even when a label has no subscriptions.
pub fn captures(literal: &LitStr) -> Result<Vec<Ident>> {
    let value = literal.value();
    let mut chars = value.chars().peekable();
    let mut names = Vec::new();
    while let Some(c) = chars.next() {
        if c != '{' && c != '}' {
            continue;
        }
        if chars.next_if_eq(&c).is_some() {
            continue;
        }
        if c == '}' {
            return Err(Error::new(literal.span(), "unmatched `}` in page text"));
        }
        let mut capture = String::new();
        loop {
            match chars.next() {
                Some('}') => break,
                Some(c) => capture.push(c),
                None => return Err(Error::new(literal.span(), "unclosed `{` in page text")),
            }
        }
        let field = capture.split(':').next().unwrap_or("");
        let mut name = syn::parse_str::<Ident>(field).map_err(|_| {
            Error::new(
                literal.span(),
                "expected a named model field, e.g. {brightness:>3}",
            )
        })?;
        name.set_span(literal.span());
        if !names.contains(&name) {
            names.push(name);
        }
    }
    Ok(names)
}
pub fn text(page: &Page, kind: &Tokens, literal: &LitStr) -> Result<Tokens> {
    let names = captures(literal)?;
    if names.is_empty() {
        let value = literal.value();
        let literal = LitStr::new(&value.replace("{{", "{").replace("}}", "}"), literal.span());
        return Ok(quote!(#literal));
    }
    let core = &page.core;
    let sources = sources(page, &names)?;
    Ok(
        quote!(&const { #core::output!(text(#kind), [#(ref #sources),*], #literal, #(#names = #names),*) }),
    )
}

use syn::visit::Visit;
use syn::{Expr, Ident, Macro, Path};

pub(super) enum Root<'a> {
    Sql {
        start: u32,
        path: &'a Path,
    },
    Call {
        start: u32,
        path: &'a Path,
        args: &'a syn::punctuated::Punctuated<Expr, syn::Token![,]>,
    },
    Local(&'a Ident),
}

pub(super) struct Built<'a> {
    pub root: Root<'a>,
    pub binds: Vec<Option<&'a Expr>>,
    mutations: super::mutations::Names,
}

pub(super) fn built(expr: &Expr) -> Option<Built<'_>> {
    match expr {
        Expr::Paren(inner) => built(&inner.expr),
        Expr::MethodCall(call)
            if (call.method == "bind" || call.method == "persistent") && call.args.len() == 1 =>
        {
            let mut built = built(&call.receiver)?;
            let argument = call.args.first()?;
            // The receiver captures its binds before this argument runs.
            if call.method == "bind" {
                built
                    .binds
                    .push((!built.mutations.affects(argument)).then_some(argument));
            }
            built.mutations.visit_expr(argument);
            Some(built)
        }
        Expr::Call(call) => {
            let path = super::super::callee::path(&call.func)?;
            Some(Built {
                root: Root::Call {
                    start: byte_start(call),
                    path,
                    args: &call.args,
                },
                binds: Vec::new(),
                mutations: Default::default(),
            })
        }
        Expr::Macro(invocation) if sql_macro(&invocation.mac) => Some(Built {
            root: Root::Sql {
                start: byte_start(&invocation.mac),
                path: &invocation.mac.path,
            },
            binds: Vec::new(),
            mutations: Default::default(),
        }),
        Expr::Path(path) => path.path.get_ident().map(|name| Built {
            root: Root::Local(name),
            binds: Vec::new(),
            mutations: Default::default(),
        }),
        _ => None,
    }
}

pub(super) fn byte_start(spanned: &impl syn::spanned::Spanned) -> u32 {
    spanned.span().byte_range().start as u32
}

pub(super) fn sql_macro(invocation: &Macro) -> bool {
    matches!(
        invocation
            .path
            .segments
            .last()
            .map(|segment| segment.ident.to_string())
            .as_deref(),
        Some(
            "query"
                | "query_as"
                | "query_scalar"
                | "query_unchecked"
                | "query_as_unchecked"
                | "query_scalar_unchecked"
        )
    )
}

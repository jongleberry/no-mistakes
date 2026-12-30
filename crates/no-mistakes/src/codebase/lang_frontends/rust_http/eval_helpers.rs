use super::eval::RouterValue;
use super::resolve::{path_segments, EvalCtx};
use syn::{Expr, ExprLit, Lit, Pat};

// Keep registration statements on an existing router and Actix resource declarations.
// A fresh builder chain ending in a semicolon never reaches the returned router.
pub(super) fn discarded_builder(mut expr: &Expr, ctx: EvalCtx<'_>) -> bool {
    while let Expr::MethodCall(call) = expr {
        expr = &call.receiver;
    }
    let Expr::Call(call) = expr else { return false };
    let Expr::Path(path) = call.func.as_ref() else {
        return false;
    };
    let segs = path_segments(&path.path);
    path.path
        .segments
        .last()
        .is_some_and(|s| s.ident == "new" || s.ident == "build")
        || ctx.resolve_helper(&segs).is_some()
}

impl RouterValue {
    pub(super) fn into_routes(
        self,
    ) -> Vec<crate::codebase::lang_frontends::http_evidence::NativeRouteFact> {
        match self {
            Self::Routes(r) => r,
            Self::NotRouter => Vec::new(),
        }
    }
}

pub(super) fn pat_ident(pat: &Pat) -> Option<String> {
    match pat {
        Pat::Ident(ident) => Some(ident.ident.to_string()),
        Pat::Type(t) => pat_ident(&t.pat),
        _ => None,
    }
}

pub(super) fn lit_str(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Lit(ExprLit {
            lit: Lit::Str(s), ..
        }) => Some(s.value()),
        Expr::Paren(p) => lit_str(&p.expr),
        _ => None,
    }
}

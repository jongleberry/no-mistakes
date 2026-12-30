use super::eval::RouterValue;
use crate::codebase::lang_frontends::http_evidence::NativeRouteFact;
use std::collections::HashMap;
use syn::{Expr, ExprLit, ExprMacro, Lit, Pat};

// Keep registration statements on an existing router and Actix resource declarations.
// A fresh builder chain ending in a semicolon never reaches the returned router.
pub(super) fn discarded_builder(
    mut expr: &Expr,
    helpers: &HashMap<String, Vec<NativeRouteFact>>,
) -> bool {
    while let Expr::MethodCall(call) = expr {
        expr = &call.receiver;
    }
    let Expr::Call(call) = expr else { return false };
    let Expr::Path(path) = call.func.as_ref() else {
        return false;
    };
    path.path.segments.last().is_some_and(|s| {
        s.ident == "new" || s.ident == "build" || helpers.contains_key(&s.ident.to_string())
    })
}

impl RouterValue {
    pub(super) fn into_routes(self) -> Vec<NativeRouteFact> {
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

pub(super) fn route_macro_handlers(mac: &ExprMacro) -> Option<Vec<String>> {
    if !mac
        .mac
        .path
        .segments
        .last()
        .is_some_and(|s| s.ident == "routes")
    {
        return None;
    }
    let tokens = mac.mac.tokens.to_string();
    let handlers = tokens
        .split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .filter_map(|part| {
            let normalized = part
                .split("::")
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join("::");
            let trimmed = normalized.strip_prefix("self::").unwrap_or(&normalized);
            if trimmed.starts_with("crate::") || trimmed.starts_with("super::") {
                return None;
            }
            Some(trimmed.to_owned())
        })
        .collect();
    Some(handlers)
}

use syn::{Expr, ExprLit, ExprMacro, Lit, Pat};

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

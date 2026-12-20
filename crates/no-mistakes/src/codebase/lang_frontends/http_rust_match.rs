use std::collections::HashSet;
use syn::{Expr, ExprLit, Lit, Type};

pub(super) fn is_reqwest_free_get(func: &Expr) -> bool {
    let Expr::Path(path) = func else {
        return false;
    };
    let segs: Vec<_> = path
        .path
        .segments
        .iter()
        .map(|s| s.ident.to_string())
        .collect();
    matches!(
        segs.iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .as_slice(),
        ["reqwest", "get"] | ["reqwest", "blocking", "get"]
    )
}

pub(super) fn is_reqwest_client_type(ty: &Type) -> bool {
    match ty {
        Type::Reference(r) => is_reqwest_client_type(&r.elem),
        Type::Path(p) => p.path.segments.last().is_some_and(|s| s.ident == "Client"),
        _ => false,
    }
}

fn is_reqwest_path_call(expr: &Expr, method: &str) -> bool {
    let Expr::Call(call) = expr else {
        return false;
    };
    let Expr::Path(p) = call.func.as_ref() else {
        return false;
    };
    let segs: Vec<_> = p
        .path
        .segments
        .iter()
        .map(|s| s.ident.to_string())
        .collect();
    let refs: Vec<&str> = segs.iter().map(String::as_str).collect();
    refs.as_slice() == ["reqwest", "Client", method]
        || refs.as_slice() == ["reqwest", "blocking", "Client", method]
        || refs.as_slice() == ["Client", method]
}

pub(super) fn is_reqwest_client_expr(expr: &Expr, clients: &HashSet<String>) -> bool {
    match expr {
        Expr::Path(p) => p
            .path
            .get_ident()
            .is_some_and(|id| clients.contains(&id.to_string())),
        Expr::Reference(r) => is_reqwest_client_expr(&r.expr, clients),
        Expr::Paren(p) => is_reqwest_client_expr(&p.expr, clients),
        Expr::Call(_) => is_reqwest_path_call(expr, "new"),
        Expr::MethodCall(mc) => {
            matches!(
                mc.method.to_string().as_str(),
                "build" | "unwrap" | "expect"
            ) && (is_reqwest_builder_expr(&mc.receiver)
                || is_reqwest_client_expr(&mc.receiver, clients))
        }
        _ => false,
    }
}

fn is_reqwest_builder_expr(expr: &Expr) -> bool {
    match expr {
        Expr::Call(_) => is_reqwest_path_call(expr, "builder"),
        Expr::MethodCall(mc) => is_reqwest_builder_expr(&mc.receiver),
        _ => false,
    }
}

pub(super) fn reqwest_verb(name: &str) -> Option<&'static str> {
    match name {
        "get" => Some("GET"),
        "post" => Some("POST"),
        "put" => Some("PUT"),
        "patch" => Some("PATCH"),
        "delete" => Some("DELETE"),
        "head" => Some("HEAD"),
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

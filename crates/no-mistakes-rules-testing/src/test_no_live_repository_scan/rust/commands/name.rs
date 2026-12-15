use syn::{Expr, ExprCall, Lit};

pub(super) fn command_new_name(call: &ExprCall) -> Option<String> {
    let Expr::Path(func) = &*call.func else {
        return None;
    };
    let segs: Vec<_> = func
        .path
        .segments
        .iter()
        .map(|s| s.ident.to_string())
        .collect();
    let tail: Vec<_> = segs.iter().map(String::as_str).collect();
    if !matches!(tail.as_slice(), [.., "Command", "new"]) || call.args.len() != 1 {
        return None;
    }
    if let Expr::Macro(m) = &call.args[0] {
        if m.mac.path.segments.last().is_some_and(|s| s.ident == "env") {
            if let Ok(lit) = syn::parse2::<syn::LitStr>(m.mac.tokens.clone()) {
                return lit
                    .value()
                    .strip_prefix("CARGO_BIN_EXE_")
                    .map(str::to_string);
            }
        }
    }
    literal_str(&call.args[0]).and_then(|s| s.rsplit(['/', '\\']).next().map(str::to_string))
}

pub(super) fn literal_str(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Lit(l) => match &l.lit {
            Lit::Str(s) => Some(s.value()),
            _ => None,
        },
        Expr::Reference(r) => literal_str(&r.expr),
        _ => None,
    }
}

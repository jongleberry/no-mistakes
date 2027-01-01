fn base_type(expr: &Expr) -> Option<(String, bool)> {
    match expr {
        Expr::Subscript(subscript) => dotted(&subscript.value).map(|base| (base, true)),
        _ => dotted(expr).map(|base| (base, false)),
    }
}

fn type_name(expr: &Expr) -> Option<String> {
    match expr {
        Expr::StringLiteral(literal) => {
            let mut parts = literal.value.iter();
            let value = parts.next()?.as_str();
            if parts.next().is_none() && valid_type_name(value) {
                Some(value.to_owned())
            } else {
                None
            }
        }
        Expr::Subscript(subscript) => type_name(&subscript.value),
        _ => dotted(expr),
    }
}

fn valid_type_name(value: &str) -> bool {
    !value.is_empty()
        && value.split('.').all(|part| {
            let mut chars = part.chars();
            chars
                .next()
                .is_some_and(|first| first == '_' || unicode_ident::is_xid_start(first))
                && chars.all(|c| c == '_' || unicode_ident::is_xid_continue(c))
        })
}

pub(crate) fn dotted(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Name(name) => Some(name.id.to_string()),
        Expr::Attribute(attr) => Some(format!("{}.{}", dotted(&attr.value)?, attr.attr)),
        _ => None,
    }
}

use syn::{Pat, Type};
pub(crate) fn unwrap_paren_pat(mut pat: &Pat) -> &Pat {
    while let Pat::Paren(inner) = pat {
        pat = inner.pat.as_ref();
    }
    pat
}

pub(crate) fn impl_type_name(ty: &Type) -> String {
    match ty {
        Type::Path(p) => p
            .path
            .segments
            .last()
            .map_or_else(|| "impl".into(), |s| s.ident.to_string()),
        Type::Reference(r) => impl_type_name(&r.elem),
        _ => "impl".to_string(),
    }
}

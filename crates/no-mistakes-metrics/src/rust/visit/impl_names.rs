use syn::{ItemImpl, Path, Type};

fn path_name(path: &Path) -> String {
    let prefix = if path.leading_colon.is_some() {
        "::"
    } else {
        ""
    };
    let segments = path
        .segments
        .iter()
        .map(|segment| segment.ident.to_string())
        .collect::<Vec<_>>()
        .join("::");
    format!("{prefix}{segments}")
}

pub(super) fn impl_scope(item: &ItemImpl, ty: &str) -> String {
    match &item.trait_ {
        Some((path, _)) => format!("<{ty} as {}>", path_name(path)),
        None => ty.to_owned(),
    }
}

pub(super) fn qualified_receiver(ty: &Type) -> Option<String> {
    match ty {
        Type::Path(path) => Some(path_name(&path.path)),
        Type::Reference(reference) => {
            let inner = qualified_receiver(&reference.elem)?;
            let qualifier = if reference.mutability.is_some() {
                "&mut "
            } else {
                "&"
            };
            Some(format!("{qualifier}{inner}"))
        }
        _ => None,
    }
}

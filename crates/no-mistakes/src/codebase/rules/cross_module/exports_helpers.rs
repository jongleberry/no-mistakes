fn import_kind(type_only: bool) -> ImportKind {
    if type_only {
        ImportKind::Type
    } else {
        ImportKind::Static
    }
}

fn merge_star_binding<'a>(left: Binding<'a>, right: Binding<'a>) -> Binding<'a> {
    match (left, right) {
        (Binding::Missing, binding) | (binding, Binding::Missing) => binding,
        (left, right) if left == right => left,
        _ => Binding::Unknown,
    }
}

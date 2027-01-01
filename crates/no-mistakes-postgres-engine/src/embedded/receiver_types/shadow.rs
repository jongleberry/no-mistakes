use super::Type;
pub(super) fn shadow(ty: &mut Type, start: u32, shadows: &[(String, oxc_span::Span)]) {
    let hidden = |name: &str| {
        shadows
            .iter()
            .any(|(key, span)| key == name && span.start <= start && start < span.end)
    };
    match ty {
        Type::Name(name) | Type::Applied(name) | Type::Qualified(name, _) if hidden(name) => {
            *ty = Type::Generic("generic or shadowed type");
        }
        Type::Readonly(_) if hidden("Readonly") => {
            *ty = Type::Generic("shadowed Readonly");
        }
        Type::Union(types) | Type::Intersection(types) => {
            types.iter_mut().for_each(|ty| shadow(ty, start, shadows));
        }
        Type::Readonly(inner)
        | Type::Project(inner, _)
        | Type::Promise(inner)
        | Type::Optional(inner)
        | Type::Call(inner, ..) => {
            shadow(inner, start, shadows);
        }
        Type::Method(items) => items
            .iter_mut()
            .for_each(|sig| shadow(&mut sig.result, start, shadows)),
        Type::Object(fields, ..) => fields
            .values_mut()
            .for_each(|ty| shadow(ty, start, shadows)),
        _ => {}
    }
}

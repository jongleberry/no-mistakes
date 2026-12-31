use super::{children, strings, LangFileFacts, Mapping, Node};

pub(super) fn keys(array: Node<'_>, source: &str) -> Vec<String> {
    children(array)
        .filter(|item| item.kind() == "array_element_initializer")
        .filter_map(|item| {
            let mut parts = children(item);
            let key = parts.next()?;
            parts.next()?;
            strings::decode(key, source)
        })
        .collect()
}

pub(super) fn parameters(method: Node<'_>, source: &str) -> Vec<String> {
    method
        .child_by_field_name("parameters")
        .into_iter()
        .flat_map(children)
        .filter_map(|param| {
            let value = param.child_by_field_name("default_value")?;
            if matches!(
                value.kind(),
                "array_creation_expression" | "object_creation_expression"
            ) {
                return None;
            }
            let name = param.child_by_field_name("name")?;
            Some(source[name.byte_range()].strip_prefix('$')?.to_owned())
        })
        .collect()
}

// Only trailing variables on the combined class and method path can be omitted.
// Keep inline markers until after locale pairing and prefix composition.
pub(super) fn emit(
    route: &Mapping,
    prefix: &Mapping,
    parameters: &[String],
    handler: &str,
    file: &mut LangFileFacts,
) {
    let start = file.routes.len();
    route.emit(prefix, handler, file);
    for index in start..file.routes.len() {
        let fact = &mut file.routes[index];
        let path = std::mem::take(&mut fact.path);
        fact.path = path.replace("?}", "}");
        let mut current = path.as_str();
        while let Some((base, segment)) = current.rsplit_once('/') {
            let Some(name) = segment.strip_prefix('{').and_then(|s| s.strip_suffix('}')) else {
                break;
            };
            if name.contains(['{', '}'])
                || !(name.ends_with('?')
                    || route
                        .defaults
                        .iter()
                        .chain(&prefix.defaults)
                        .chain(parameters)
                        .any(|key| key == name))
            {
                break;
            }
            let mut short = file.routes[index].clone();
            short.path = if base.is_empty() {
                "/".into()
            } else {
                base.replace("?}", "}")
            };
            file.routes.push(short);
            current = base;
        }
    }
}

/// Package name, subpath and `@types` name of a bare specifier.
pub(super) fn package_name(specifier: &str) -> Option<(String, String, String)> {
    if specifier.contains(['\\', ':', '#', '?']) {
        return None;
    }
    let parts: Vec<_> = specifier.split('/').collect();
    if parts
        .iter()
        .any(|part| part.is_empty() || matches!(*part, "." | ".."))
    {
        return None;
    }
    let count = if specifier.starts_with('@') { 2 } else { 1 };
    if parts.len() < count || parts.first() == Some(&"@") {
        return None;
    }
    let name = parts[..count].join("/");
    let types_name = if count == 2 {
        format!("{}__{}", parts[0].strip_prefix('@')?, parts[1])
    } else {
        name.clone()
    };
    Some((name, parts[count..].join("/"), types_name))
}

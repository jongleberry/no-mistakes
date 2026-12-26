use super::{syntax, BTreeMap, BTreeSet};

pub(super) fn record_local_path(
    path: &syntax::ScopedPath,
    module: Option<&str>,
    imports: &mut BTreeSet<String>,
    import_lines: &mut BTreeMap<String, u32>,
) {
    let mut parts: Vec<_> = module
        .into_iter()
        .flat_map(|m| m.split('.'))
        .chain(path.scope.iter().map(String::as_str))
        .collect();
    let mut rest = path.segments.as_slice();
    match rest[0].as_str() {
        "crate" => {
            parts.clear();
            rest = &rest[1..];
        }
        "self" => rest = &rest[1..],
        "super" => {
            while rest.first().is_some_and(|s| s == "super") {
                parts.pop();
                rest = &rest[1..];
            }
        }
        _ => unreachable!(),
    }
    parts.extend(rest.iter().map(String::as_str));
    if path.import != Some(true) {
        parts.pop();
    }
    while !parts.is_empty() {
        let specifier = parts.join(".");
        if let Some(line) = path.use_line {
            import_lines
                .entry(specifier.clone())
                .and_modify(|first| *first = (*first).min(line))
                .or_insert(line);
        }
        imports.insert(specifier);
        parts.pop();
    }
}

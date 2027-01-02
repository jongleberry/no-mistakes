// Recognition is independent of whether the matched key resolves. A blocked
// imports key is a known unresolved dependency, never an external package.
fn matching_subpath<'a, 'b>(
    exports: &'a serde_json::Value,
    subpath: &'b str,
) -> Option<(&'a serde_json::Value, Option<&'b str>)> {
    matched_entry(exports, subpath).map(|(_, value, capture)| (value, capture))
}

fn matched_entry<'a, 'b>(
    exports: &'a serde_json::Value,
    subpath: &'b str,
) -> Option<(&'a str, &'a serde_json::Value, Option<&'b str>)> {
    let serde_json::Value::Object(map) = exports else {
        return None;
    };

    if let Some((key, value)) = map.get_key_value(subpath) {
        return Some((key, value, None));
    }

    let key = if subpath.starts_with('#') {
        crate::ts_resolver::strip_specifier_query_fragment(subpath)
    } else {
        subpath
    };
    let fallback = (key.len() != subpath.len()).then_some(key);
    if let Some((key, value)) = fallback.and_then(|key| map.get_key_value(key)) {
        return Some((key, value, None));
    }

    let mut patterns: Vec<_> = map
        .iter()
        .filter_map(|(pattern, value)| Some((pattern, value, pattern.find('*')?)))
        .collect();
    patterns.sort_by(compare_export_patterns);

    // A suffix can be literal pattern text (#foo/*?raw), but a generic
    // wildcard (#foo/*) must not substitute loader metadata into a filename.
    for candidate in std::iter::once(subpath).chain(fallback) {
        for &(pattern, value, star_idx) in &patterns {
            let suffix = &pattern[star_idx + 1..];
            let Some(capture) = candidate
                .strip_prefix(&pattern[..star_idx])
                .and_then(|rest| rest.strip_suffix(suffix))
            else {
                continue;
            };
            if suffix.contains('*')
                || capture.is_empty()
                || (fallback.is_some() && capture.contains(['?', '#']))
            {
                continue;
            }
            return Some((pattern, value, Some(capture)));
        }
    }

    None
}

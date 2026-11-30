pub(crate) fn normalize_route_pattern(raw: &str) -> String {
    let mut parameter = false;
    let end = raw
        .char_indices()
        .find_map(|(index, ch)| match ch {
            '{' => {
                parameter = true;
                None
            }
            '}' => {
                parameter = false;
                None
            }
            '?' | '#' if !parameter => Some(index),
            _ => None,
        })
        .unwrap_or(raw.len());
    let path = raw[..end].trim_end_matches('/');
    let mut normalized = String::new();
    for segment in path.trim_start_matches('/').split('/') {
        normalized.push('/');
        let Some(parameter) = segment
            .strip_prefix('{')
            .and_then(|part| part.strip_suffix('}'))
        else {
            normalized.push_str(segment);
            continue;
        };
        let standalone = !parameter.contains(['{', '}']);
        if standalone && parameter.starts_with('*') {
            normalized.push_str("**");
        } else {
            let name = parameter.split([':', '}', '{']).next().unwrap_or(parameter);
            normalized.push(':');
            normalized.push_str(name.trim_end_matches('?'));
            if standalone && (parameter.ends_with('?') || name.ends_with('?')) {
                normalized.push('?');
            }
        }
    }
    normalized
}

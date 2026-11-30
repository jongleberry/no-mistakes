pub(crate) fn normalize_route_pattern(raw: &str) -> String {
    let mut parameter = false;
    let end = route_punctuation(raw)
        .find_map(|(index, ch)| match ch {
            "{" => {
                parameter = true;
                None
            }
            "}" => {
                parameter = false;
                None
            }
            "?" | "#" if !parameter => Some(index),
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
        let standalone = !route_punctuation(parameter).any(|(_, token)| matches!(token, "{" | "}"));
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

fn route_punctuation(source: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut punctuation = source.match_indices(['{', '}', '?', '#']).peekable();
    std::iter::from_fn(move || loop {
        let (offset, token) = punctuation.next()?;
        if matches!(token, "{" | "}") && punctuation.peek() == Some(&(offset + 1, token)) {
            punctuation.next();
        } else {
            return Some((offset, token));
        }
    })
}

pub(crate) fn normalize_route_pattern(raw: &str) -> String {
    let end = route_separators(raw)
        .find(|(_, token)| *token != "/")
        .map_or(raw.len(), |(offset, _)| offset);
    let path = raw[..end].trim_matches('/');
    let mut normalized = String::new();
    let mut start = 0;
    for end in route_separators(path)
        .map(|(offset, _)| offset)
        .chain(std::iter::once(path.len()))
    {
        let segment = &path[start..end];
        start = end + 1;
        normalized.push('/');
        if let Some(rocket) = segment
            .strip_prefix('<')
            .and_then(|part| part.strip_suffix('>'))
            .filter(|part| !part.is_empty() && !part.contains(['<', '>']))
        {
            if rocket.starts_with("path:")
                || rocket.starts_with("uuid:")
                || rocket.starts_with("uuid-ci:")
            {
                // Keep the converter for the shared matcher, including mid-route captures.
                normalized.push_str(segment);
            } else if rocket.ends_with("..") {
                normalized.push_str("**");
            } else {
                normalized.push(':');
                normalized.push_str(rocket);
            }
            continue;
        }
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

fn route_separators(source: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut parameter = false;
    route_punctuation(source).filter(move |(_, token)| match *token {
        "{" => {
            parameter = true;
            false
        }
        "}" => {
            parameter = false;
            false
        }
        _ => !parameter,
    })
}

fn route_punctuation(source: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut punctuation = source.match_indices(['{', '}', '?', '#', '/']).peekable();
    std::iter::from_fn(move || loop {
        let (offset, token) = punctuation.next()?;
        if matches!(token, "{" | "}") && punctuation.peek() == Some(&(offset + 1, token)) {
            punctuation.next();
        } else {
            return Some((offset, token));
        }
    })
}

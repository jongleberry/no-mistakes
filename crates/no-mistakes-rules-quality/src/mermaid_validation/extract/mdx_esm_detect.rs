use std::ops::Range;

pub(super) fn looks_like_clear_mdx_esm(source: &str, range: Range<usize>) -> bool {
    let line_start = source[..range.start]
        .rfind(['\n', '\r'])
        .map_or(0, |index| index + 1);
    if !source[line_start..range.start]
        .bytes()
        .all(|byte| byte == b' ')
    {
        return false;
    }
    source[line_start..range.end]
        .lines()
        .next()
        .is_some_and(line_looks_like_clear_mdx_esm)
}

fn line_looks_like_clear_mdx_esm(line: &str) -> bool {
    let line = line.strip_prefix('\u{feff}').unwrap_or(line);
    let indent = line.bytes().take_while(|byte| *byte == b' ').count();
    if indent > 3 || line.as_bytes().get(indent) == Some(&b'\t') {
        return false;
    }
    let trimmed = &line[indent..];
    if let Some(rest) = trimmed.strip_prefix("export") {
        return clear_export_follows(rest);
    }
    trimmed
        .strip_prefix("import")
        .is_some_and(clear_import_follows)
}

fn clear_export_follows(rest: &str) -> bool {
    if rest.starts_with(['{', '*']) {
        return true;
    }
    let Some(after) = strip_required_ws(rest) else {
        return false;
    };
    if after.starts_with(['{', '*']) {
        return true;
    }
    if has_keyword(after, "default") {
        let tail = after["default".len()..].trim_start_matches([' ', '\t']);
        return tail.is_empty()
            || tail.starts_with(['{', '[', '(', '`'])
            || tail.starts_with("//")
            || tail.starts_with("/*")
            || has_keyword(tail, "function")
            || has_keyword(tail, "class")
            || has_keyword(tail, "async");
    }
    ["const", "let", "var", "function", "class", "async"]
        .iter()
        .any(|keyword| has_keyword(after, keyword))
}

fn clear_import_follows(rest: &str) -> bool {
    if rest.starts_with(['{', '*', '\'', '"']) {
        return true;
    }
    let Some(after) = strip_required_ws(rest) else {
        return false;
    };
    if after.starts_with(['{', '*', '\'', '"']) {
        return true;
    }
    let Some((_, tail)) = split_ident(after) else {
        return false;
    };
    strip_required_ws(tail)
        .and_then(|rest| rest.strip_prefix("from"))
        .and_then(strip_required_ws)
        .is_some_and(|spec| spec.starts_with(['\'', '"']))
}

fn strip_required_ws(text: &str) -> Option<&str> {
    let trimmed = text.trim_start_matches([' ', '\t']);
    (trimmed.len() < text.len()).then_some(trimmed)
}

fn has_keyword(text: &str, keyword: &str) -> bool {
    text.strip_prefix(keyword).is_some_and(|rest| {
        rest.is_empty()
            || rest
                .starts_with(|ch: char| ch.is_ascii_whitespace() || matches!(ch, '(' | '{' | '*'))
    })
}

fn split_ident(text: &str) -> Option<(&str, &str)> {
    let end = text
        .find(|ch: char| !ch.is_ascii_alphanumeric() && !matches!(ch, '_' | '$'))
        .unwrap_or(text.len());
    (end > 0).then_some(text.split_at(end))
}

#[cfg(test)]
#[path = "mdx_esm_detect/tests.rs"]
mod tests;

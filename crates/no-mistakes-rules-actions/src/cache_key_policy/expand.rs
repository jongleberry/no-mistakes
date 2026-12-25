use super::output_syntax::{is_ident, unquote};

pub(super) fn wholly_single_quoted(value: &str) -> bool {
    value.len() >= 2 && value.starts_with('\'') && value.ends_with('\'')
}

pub(super) fn same_name_expansion(value: &str, name: &str) -> bool {
    let trimmed = value.trim().trim_end_matches(';').trim();
    if wholly_single_quoted(trimmed) {
        return false;
    }
    let value = unquote(trimmed);
    if let Some(bare) = bare_ref(value) {
        return bare == name;
    }
    let Some(inner) = braced(value) else {
        return false;
    };
    inner == name
        || inner
            .strip_prefix(name)
            .is_some_and(|rest| removed(rest) || sliced(rest))
}

/// The variable whose value `${name%% *}` or `${name:0:16}` shortens.
pub(super) fn shortened(value: &str) -> Option<&str> {
    let value = value.trim().trim_end_matches("\\n");
    if wholly_single_quoted(value) {
        return None;
    }
    let inner = braced(unquote(value))?;
    let (name, rest) = inner.split_at(inner.find(['%', '#', ':'])?);
    (is_ident(name) && (removed(rest) || sliced(rest))).then_some(name)
}

fn bare_ref(value: &str) -> Option<&str> {
    let rest = value.strip_prefix('$')?;
    (!rest.starts_with('{')).then_some(rest)
}

fn braced(value: &str) -> Option<&str> {
    value
        .strip_prefix("${")
        .and_then(|body| body.strip_suffix('}'))
}

fn removed(rest: &str) -> bool {
    let pattern = rest
        .strip_prefix("%%")
        .or_else(|| rest.strip_prefix("##"))
        .or_else(|| rest.strip_prefix('%'))
        .or_else(|| rest.strip_prefix('#'));
    pattern.is_some_and(|pattern| !pattern.is_empty() && !pattern.contains('$'))
}

fn sliced(rest: &str) -> bool {
    let Some(body) = rest.strip_prefix(':') else {
        return false;
    };
    let (offset, length) = body
        .split_once(':')
        .map(|(offset, length)| (offset, Some(length)))
        .unwrap_or((body, None));
    digits(offset) && length.is_none_or(digits)
}

fn digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}

#[cfg(test)]
mod tests;

use super::dockerfile_expand::{eval_var_expr, push_bounded, unescape_single, ArgScope, ExpandError, MAX_EXPANDED_BYTES};

pub(super) fn expand_param_value(
    raw: &str,
    primary: &ArgScope,
    fallback: Option<&ArgScope>,
) -> Result<String, ExpandError> {
    if raw.len() >= 2 && raw.starts_with('\'') && raw.ends_with('\'') {
        if raw.len() > MAX_EXPANDED_BYTES {
            return Err(ExpandError::BudgetExceeded);
        }
        return Ok(unescape_single(raw));
    }
    let double_quoted = raw.len() >= 2 && raw.starts_with('"') && raw.ends_with('"');
    let body = if double_quoted {
        &raw[1..raw.len() - 1]
    } else {
        raw
    };
    let (mut out, bytes, mut index) = (String::new(), body.as_bytes(), 0);
    while index < bytes.len() {
        if double_quoted
            && bytes[index] == b'\\'
            && matches!(bytes.get(index + 1), Some(b'"' | b'\\'))
        {
            push_bounded(&mut out, &body[index + 1..index + 2])?;
            index += 2;
            continue;
        }
        if bytes[index] != b'$' {
            let ch = body[index..].chars().next().unwrap_or_default();
            push_bounded(&mut out, &body[index..index + ch.len_utf8()])?;
            index += ch.len_utf8();
            continue;
        }
        if bytes.get(index + 1) == Some(&b'{') {
            let Some(close) = body[index + 2..].find('}') else {
                return Err(ExpandError::Unresolved(body[index..].to_owned()));
            };
            push_bounded(
                &mut out,
                eval_var_expr(&body[index + 2..index + 2 + close], primary, fallback)?,
            )?;
            index += close + 3;
            continue;
        }
        let start = index + 1;
        let mut end = start;
        while end < bytes.len()
            && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_')
            && (end > start || !bytes[end].is_ascii_digit())
        {
            end += 1;
        }
        if end == start {
            push_bounded(&mut out, "$")?;
            index += 1;
        } else {
            push_bounded(&mut out, eval_var_expr(&body[start..end], primary, fallback)?)?;
            index = end;
        }
    }
    Ok(out)
}

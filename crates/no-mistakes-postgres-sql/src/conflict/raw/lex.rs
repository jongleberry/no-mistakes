use anyhow::{bail, Result};

pub(super) fn find_keyword(sql: &str, keyword: &str, start: usize) -> Option<usize> {
    let bytes = sql.as_bytes();
    let keyword = keyword.as_bytes();
    let mut index = start;
    while index < bytes.len() {
        if let Some(end) = skip_ignored(sql, index) {
            index = end;
            continue;
        }
        if index + keyword.len() <= bytes.len()
            && bytes[index..index + keyword.len()].eq_ignore_ascii_case(keyword)
            && !is_identifier_byte(bytes.get(index.wrapping_sub(1)).copied())
            && !is_identifier_byte(bytes.get(index + keyword.len()).copied())
        {
            return Some(index);
        }
        index += 1;
    }
    None
}

/// Return the first byte after a PostgreSQL dollar-quoted string. An
/// unterminated dollar quote consumes the rest of the input, which keeps
/// keywords in a partially written function body from becoming false hits.
fn dollar_quote_end(sql: &str, start: usize) -> Option<usize> {
    let bytes = sql.as_bytes();
    let mut delimiter_end = start + 1;
    if bytes.get(delimiter_end) == Some(&b'$') {
        delimiter_end += 1;
    } else {
        if !is_dollar_tag_start(bytes.get(delimiter_end).copied()) {
            return None;
        }
        delimiter_end += 1;
        while is_dollar_tag_byte(bytes.get(delimiter_end).copied()) {
            delimiter_end += 1;
        }
        if bytes.get(delimiter_end) != Some(&b'$') {
            return None;
        }
        delimiter_end += 1;
    }
    let delimiter = &sql[start..delimiter_end];
    Some(
        sql[delimiter_end..]
            .find(delimiter)
            .map_or(bytes.len(), |offset| {
                delimiter_end + offset + delimiter.len()
            }),
    )
}

fn is_dollar_tag_start(byte: Option<u8>) -> bool {
    byte.is_some_and(|byte| byte.is_ascii_alphabetic() || byte == b'_')
}

fn is_dollar_tag_byte(byte: Option<u8>) -> bool {
    byte.is_some_and(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

pub(super) fn starts_keyword(sql: &str, start: usize, keyword: &str) -> bool {
    let end = start.saturating_add(keyword.len());
    sql.get(start..end)
        .is_some_and(|text| text.eq_ignore_ascii_case(keyword))
        && !is_identifier_byte(sql.as_bytes().get(end).copied())
}

pub(super) fn skip_whitespace(sql: &str, mut index: usize) -> usize {
    let bytes = sql.as_bytes();
    while index < bytes.len() {
        if bytes[index].is_ascii_whitespace() {
            index += 1;
        } else if let Some(end) = skip_comment(sql, index) {
            index = end;
        } else {
            break;
        }
    }
    index
}

fn skip_comment(sql: &str, start: usize) -> Option<usize> {
    let bytes = sql.as_bytes();
    if bytes.get(start..start + 2) == Some(b"--") {
        return Some(
            sql[start..]
                .find('\n')
                .map_or(bytes.len(), |offset| start + offset + 1),
        );
    }
    (bytes.get(start..start + 2) == Some(b"/*")).then(|| block_comment_end(sql, start))
}

fn block_comment_end(sql: &str, start: usize) -> usize {
    let (bytes, mut depth, mut index) = (sql.as_bytes(), 1usize, start + 2);
    while let Some(pair) = bytes.get(index..index + 2) {
        match pair {
            b"/*" => (depth, index) = (depth + 1, index + 2),
            b"*/" if depth == 1 => return index + 2,
            b"*/" => (depth, index) = (depth - 1, index + 2),
            _ => index += 1,
        }
    }
    bytes.len()
}

fn skip_ignored(sql: &str, start: usize) -> Option<usize> {
    if let Some(end) = skip_comment(sql, start) {
        return Some(end);
    }
    let bytes = sql.as_bytes();
    let delimiter = match bytes.get(start)? {
        b'$' => return dollar_quote_end(sql, start),
        d @ (b'\'' | b'"') => *d,
        _ => return None,
    };
    let mut index = start + 1;
    while index < bytes.len() {
        if bytes[index] == delimiter && bytes.get(index + 1) != Some(&delimiter) {
            return Some(index + 1);
        }
        index += 1 + usize::from(bytes[index] == delimiter);
    }
    Some(bytes.len())
}

pub(super) fn matching_parenthesis(sql: &str, open: usize) -> Result<usize> {
    let (bytes, mut depth, mut index) = (sql.as_bytes(), 0usize, open);
    while index < bytes.len() {
        if let Some(end) = skip_ignored(sql, index) {
            index = end;
            continue;
        }
        match bytes[index] {
            b'(' => depth += 1,
            b')' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Ok(index);
                }
            }
            _ => {}
        }
        index += 1;
    }
    bail!("unclosed ON CONFLICT target")
}

/// Split a conflict target without crossing nested SQL delimiters.
pub(super) fn split_top_level(sql: &str) -> Vec<String> {
    let mut expressions = Vec::new();
    let (bytes, mut start, mut depth, mut index) = (sql.as_bytes(), 0usize, 0usize, 0usize);
    while index < bytes.len() {
        if let Some(end) = skip_ignored(sql, index) {
            index = end;
            continue;
        }
        match bytes[index] {
            b'(' => depth += 1,
            b')' => depth = depth.saturating_sub(1),
            b',' if depth == 0 => {
                expressions.push(sql[start..index].trim().to_string());
                start = index + 1;
            }
            _ => {}
        }
        index += 1;
    }
    let final_expression = sql[start..].trim();
    if !final_expression.is_empty() {
        expressions.push(final_expression.to_string());
    }
    expressions
}

pub(super) fn take_identifier(sql: &str, start: usize) -> Result<(String, usize)> {
    let bytes = sql.as_bytes();
    if bytes.get(start) == Some(&b'"') {
        let end = sql[start + 1..]
            .find('"')
            .map(|offset| start + offset + 2)
            .ok_or_else(|| anyhow::anyhow!("unclosed constraint identifier"))?;
        return Ok((sql[start..end].to_string(), end));
    }
    let end = bytes[start..]
        .iter()
        .position(|byte| !is_identifier_byte(Some(*byte)) && *byte != b'.')
        .map_or(bytes.len(), |offset| start + offset);
    if end == start {
        bail!("ON CONFLICT ON CONSTRAINT has no constraint name");
    }
    Ok((sql[start..end].to_string(), end))
}

fn is_identifier_byte(byte: Option<u8>) -> bool {
    byte.is_some_and(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

use super::{yaml_uses, RuleFinding};
use regex::Regex;

// Fallback when YAML fails to parse: keep simple `uses:` findings alongside the unanalyzable diagnostic.
pub(super) fn append_malformed_uses(
    content: &str,
    file: &str,
    uses_re: &Regex,
    sha_re: &Regex,
    version_re: &Regex,
    first_line: usize,
    findings: &mut Vec<RuleFinding>,
) {
    for (i, line) in content
        .lines()
        .enumerate()
        .skip(first_line.saturating_sub(1))
    {
        let Some(caps) = uses_re.captures(line) else {
            continue;
        };
        let raw = caps.get(1).map_or("", |m| m.as_str());
        let rest = caps.get(2).map_or("", |m| m.as_str());
        let Some((token, trailing)) = extract_uses_value(raw, rest) else {
            continue;
        };
        let uses_value = token
            .strip_prefix('"')
            .and_then(|s| s.strip_suffix('"'))
            .or_else(|| token.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')))
            .unwrap_or(token);
        if yaml_uses::exempt(uses_value) {
            continue;
        }
        if let Some(finding) =
            yaml_uses::unpinned_finding(file, i + 1, uses_value, sha_re, version_re, trailing)
        {
            findings.push(finding);
        }
    }
}

fn extract_uses_value<'a>(first: &'a str, rest: &'a str) -> Option<(&'a str, &'a str)> {
    let mut token = first;
    let mut tail = rest;
    loop {
        if token.starts_with('&') || token.starts_with('!') {
            let trimmed = tail.trim_start();
            let (next, after) = split_first_token(trimmed)?;
            token = next;
            tail = after;
            continue;
        }
        if is_yaml_syntax_token(token) {
            return None;
        }
        return Some((token, tail.trim()));
    }
}

fn split_first_token(text: &str) -> Option<(&str, &str)> {
    if text.is_empty() {
        return None;
    }
    match text.find(char::is_whitespace) {
        Some(end) => Some((&text[..end], &text[end..])),
        None => Some((text, "")),
    }
}

pub(super) fn is_yaml_syntax_token(raw: &str) -> bool {
    if raw.is_empty() || matches!(raw.as_bytes()[0], b'&' | b'*' | b'!' | b'#') {
        return true;
    }
    let Some(rest) = raw.strip_prefix('|').or_else(|| raw.strip_prefix('>')) else {
        return false;
    };
    let (mut chomp, mut indent) = (false, false);
    rest.bytes().all(|byte| match byte {
        b'-' | b'+' if !chomp => {
            chomp = true;
            true
        }
        b'1'..=b'9' if !indent => {
            indent = true;
            true
        }
        _ => false,
    })
}

pub(super) fn block_header_line(
    source_lines: &[&str],
    key_line: usize,
    value_line: usize,
) -> Option<usize> {
    (key_line..value_line).rev().find(|&candidate| {
        source_lines.get(candidate - 1).is_some_and(|line| {
            let trimmed = line.trim_start();
            let rest = if candidate == key_line {
                trimmed
                    .split_once(':')
                    .map_or("", |(_, after)| after.trim_start())
            } else {
                trimmed
            };
            rest.starts_with('|') || rest.starts_with('>')
        })
    })
}

pub(super) fn trailing_comment(line: &str, initial_quote: Option<char>) -> Option<&str> {
    let mut quote = initial_quote;
    let mut chars = line.char_indices().peekable();
    let mut prev: Option<char> = None;
    while let Some((idx, ch)) = chars.next() {
        match quote {
            Some('"') => {
                if ch == '\\' {
                    chars.next();
                } else if ch == '"' {
                    quote = None;
                }
            }
            Some(_) => {
                if ch == '\'' {
                    if chars.peek().is_some_and(|&(_, next)| next == '\'') {
                        chars.next();
                    } else {
                        quote = None;
                    }
                }
            }
            None => {
                let prev_ws = prev.is_none_or(char::is_whitespace);
                if ch == '#' && prev_ws {
                    return Some(line[idx..].trim());
                }
                let at_scalar_start = prev_ws || matches!(prev, Some(':' | ',' | '[' | '{'));
                if (ch == '"' || ch == '\'') && at_scalar_start {
                    quote = Some(ch);
                }
            }
        }
        prev = Some(ch);
    }
    None
}

#[cfg(test)]
mod tests;

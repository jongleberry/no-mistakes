use super::super::RULE_ID;
use anyhow::{bail, Result};
use regex::{Captures, Regex};

#[derive(Debug, Clone)]
pub(in super::super) struct NameTemplate {
    parts: Vec<TemplatePart>,
    uses_captures: bool,
}

#[derive(Debug, Clone)]
enum TemplatePart {
    Literal(String),
    GroupIndex(usize),
    GroupName(String),
}

impl NameTemplate {
    pub(super) fn literal(raw: &str) -> Self {
        Self {
            parts: vec![TemplatePart::Literal(raw.to_string())],
            uses_captures: false,
        }
    }

    pub(in super::super) fn uses_captures(&self) -> bool {
        self.uses_captures
    }

    pub(in super::super) fn expand(&self, captures: Option<&Captures<'_>>) -> String {
        let mut out = String::new();
        for part in &self.parts {
            match part {
                TemplatePart::Literal(text) => out.push_str(text),
                TemplatePart::GroupIndex(index) => {
                    if let Some(matched) = captures.and_then(|caps| caps.get(*index)) {
                        out.push_str(matched.as_str());
                    }
                }
                TemplatePart::GroupName(name) => {
                    if let Some(matched) = captures.and_then(|caps| caps.name(name)) {
                        out.push_str(matched.as_str());
                    }
                }
            }
        }
        out
    }
}

pub(super) fn parse_name_template(
    option: &str,
    raw: &str,
    pattern: Option<&Regex>,
) -> Result<NameTemplate> {
    if raw.trim().is_empty() {
        bail!("{RULE_ID} option {option}: blank column name");
    }
    let bytes = raw.as_bytes();
    let mut parts = Vec::new();
    let mut literal = String::new();
    let mut uses_captures = false;
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] != b'$' {
            let ch = raw[index..].chars().next().expect("valid utf-8 boundary");
            literal.push(ch);
            index += ch.len_utf8();
            continue;
        }
        let next = bytes.get(index + 1).copied();
        if next == Some(b'$') {
            literal.push('$');
            index += 2;
            continue;
        }
        if !literal.is_empty() {
            parts.push(TemplatePart::Literal(std::mem::take(&mut literal)));
        }
        let (part, next_index) = parse_capture(option, raw, index, pattern)?;
        parts.push(part);
        uses_captures = true;
        index = next_index;
    }
    if !literal.is_empty() {
        parts.push(TemplatePart::Literal(literal));
    }
    Ok(NameTemplate {
        parts,
        uses_captures,
    })
}

fn parse_capture(
    option: &str,
    raw: &str,
    start: usize,
    pattern: Option<&Regex>,
) -> Result<(TemplatePart, usize)> {
    let rest = &raw[start + 1..];
    if let Some(braced) = rest.strip_prefix('{') {
        let Some(end) = braced.find('}') else {
            bail!("{RULE_ID} option {option}: unclosed capture in {raw}");
        };
        let token = &braced[..end];
        let part = validate_capture_token(option, token, &format!("${{{token}}}"), pattern)?;
        return Ok((part, start + 2 + end + 1));
    }
    let first = rest.as_bytes().first().copied();
    if first.is_some_and(|byte| byte.is_ascii_digit()) {
        let len = rest.bytes().take_while(u8::is_ascii_digit).count();
        let token = &rest[..len];
        let part = validate_capture_token(option, token, &format!("${token}"), pattern)?;
        return Ok((part, start + 1 + len));
    }
    if first.is_some_and(|byte| byte.is_ascii_alphabetic() || byte == b'_') {
        let len = rest
            .bytes()
            .take_while(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
            .count();
        let token = &rest[..len];
        let part = validate_capture_token(option, token, &format!("${token}"), pattern)?;
        return Ok((part, start + 1 + len));
    }
    bail!("{RULE_ID} option {option}: invalid capture reference in {raw}");
}

fn validate_capture_token(
    option: &str,
    token: &str,
    display: &str,
    pattern: Option<&Regex>,
) -> Result<TemplatePart> {
    if token.is_empty() {
        bail!("{RULE_ID} option {option}: empty capture {display}");
    }
    if token.bytes().all(|byte| byte.is_ascii_digit()) {
        let group = token
            .parse::<usize>()
            .map_err(|_| anyhow::anyhow!("{RULE_ID} option {option}: unknown capture {display}"))?;
        let captures_len = pattern.map_or(0, Regex::captures_len);
        if group == 0 || group >= captures_len {
            bail!("{RULE_ID} option {option}: unknown capture {display}");
        }
        return Ok(TemplatePart::GroupIndex(group));
    }
    let valid_ident = token
        .bytes()
        .next()
        .is_some_and(|byte| byte.is_ascii_alphabetic() || byte == b'_')
        && token
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_');
    if !valid_ident {
        bail!("{RULE_ID} option {option}: invalid capture {display}");
    }
    let known = pattern.is_some_and(|regex| regex.capture_names().any(|name| name == Some(token)));
    if !known {
        bail!("{RULE_ID} option {option}: unknown capture {display}");
    }
    Ok(TemplatePart::GroupName(token.to_string()))
}

use crate::script_expressions::expressions::expressions;

pub(crate) fn env_reads(text: &str) -> (Vec<String>, bool) {
    let mut names = Vec::new();
    let mut unknown = false;
    for expression in expressions(text) {
        scan_expression(&expression, &mut names, &mut unknown);
    }
    (names, unknown)
}

pub(crate) fn env_reads_bare_expression(text: &str) -> (Vec<String>, bool) {
    let mut names = Vec::new();
    let mut unknown = false;
    scan_expression(text, &mut names, &mut unknown);
    (names, unknown)
}

fn scan_expression(expression: &str, names: &mut Vec<String>, unknown: &mut bool) {
    let chars: Vec<char> = expression.chars().collect();
    let mut index = 0;
    while index < chars.len() {
        if matches!(chars[index], '\'' | '"') {
            index = skip_quote(&chars, index);
            continue;
        }
        if !is_env_token(&chars, index) {
            index += 1;
            continue;
        }
        index += 3;
        while chars.get(index).is_some_and(|ch| ch.is_whitespace()) {
            index += 1;
        }
        match chars.get(index) {
            Some('.') => {
                index += 1;
                let start = index;
                while chars.get(index).is_some_and(|ch| name_char(*ch)) {
                    index += 1;
                }
                if start == index {
                    *unknown = true;
                } else {
                    names.push(chars[start..index].iter().collect());
                }
            }
            Some('[') => {
                index += 1;
                while chars.get(index).is_some_and(|ch| ch.is_whitespace()) {
                    index += 1;
                }
                if !matches!(chars.get(index), Some('\'') | Some('"')) {
                    *unknown = true;
                    continue;
                }
                let quote = chars[index];
                let start = index + 1;
                let mut end = start;
                while end < chars.len() && chars[end] != quote {
                    end += 1;
                }
                if end >= chars.len() {
                    *unknown = true;
                } else {
                    names.push(chars[start..end].iter().collect());
                    index = end + 1;
                }
            }
            _ => *unknown = true,
        }
    }
}

fn is_env_token(chars: &[char], index: usize) -> bool {
    chars[index..].starts_with(&['e', 'n', 'v'])
        && index
            .checked_sub(1)
            .is_none_or(|before| !name_char(chars[before]) && chars[before] != '.')
        && chars.get(index + 3).is_none_or(|after| !name_char(*after))
}

/// Expression property names may contain `-`, as in `env.cache-name`.
fn name_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_' || ch == '-'
}

fn skip_quote(chars: &[char], mut index: usize) -> usize {
    let quote = chars[index];
    index += 1;
    while index < chars.len() {
        if chars[index] == '\\' {
            index += 2;
        } else if chars[index] == quote {
            return index + 1;
        } else {
            index += 1;
        }
    }
    index
}

use serde_yaml::{Mapping, Value};

use super::ScopeScan;

pub(super) fn scan_expressions(value: &Value, scan: &mut ScopeScan) {
    match value {
        Value::String(text) => {
            let (names, unknown) = env_reads(text);
            for name in names {
                scan.reader(name);
            }
            if unknown {
                scan.hide("uses a dynamic or whole `env` expression, so environment readers cannot be proven absent");
            }
        }
        Value::Sequence(items) => {
            for item in items {
                scan_expressions(item, scan);
            }
        }
        Value::Mapping(mapping) => scan_mapping(mapping, scan),
        _ => {}
    }
}

pub(super) fn scan_mapping(mapping: &Mapping, scan: &mut ScopeScan) {
    for (key, value) in mapping {
        if key.as_str() == Some("if") {
            scan_if_value(value, scan);
        }
        scan_expressions(value, scan);
    }
}

fn scan_if_value(value: &Value, scan: &mut ScopeScan) {
    let Value::String(text) = value else {
        return;
    };
    if text.contains("${{") {
        return;
    }
    let (names, unknown) = env_reads_bare_expression(text);
    for name in names {
        scan.reader(name);
    }
    if unknown {
        scan.hide("uses a dynamic or whole `env` expression, so environment readers cannot be proven absent");
    }
}

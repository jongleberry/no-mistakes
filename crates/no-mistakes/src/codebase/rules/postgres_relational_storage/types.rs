use super::builtins;
use crate::codebase::postgres::SchemaCatalog;
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Policy {
    UuidArray,
    Unknown(String),
    Identifier(String),
    Json(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct TypeShape {
    pub(super) element: String,
    pub(super) depth: u32,
}

pub(super) fn type_shape(data_type: &str) -> TypeShape {
    let (base, depth) = strip_arrays(data_type.trim());
    let without_catalog = strip_pg_catalog(base);
    let without_typmod = strip_typmods(without_catalog);
    TypeShape {
        element: fold_unquoted(&collapse_ws(&without_typmod)),
        depth,
    }
}

pub(super) fn classify(
    data_type: &str,
    allowed: &BTreeSet<String>,
    encoded: &BTreeSet<String>,
    enums: &BTreeSet<String>,
) -> Option<Policy> {
    let shape = type_shape(data_type);
    if shape.depth >= 1 && shape.element == "uuid" {
        return Some(Policy::UuidArray);
    }
    let known = builtins::is_builtin(&shape.element)
        || matches_enum(&shape.element, enums)
        || allowed.contains(&shape.element)
        || encoded.contains(&shape.element);
    if !known {
        return Some(Policy::Unknown(data_type.trim().to_string()));
    }
    if shape.depth == 0 && (shape.element == "uuid" || encoded.contains(&shape.element)) {
        return Some(Policy::Identifier(shape.element));
    }
    if shape.depth == 0 && (shape.element == "json" || shape.element == "jsonb") {
        return Some(Policy::Json(shape.element));
    }
    None
}

pub(super) fn enum_keys(catalog: &SchemaCatalog) -> BTreeSet<String> {
    let local = catalog
        .schema_enums()
        .map(|enum_type| type_shape(&enum_type.name).element)
        .collect::<BTreeSet<_>>();
    let mut names = BTreeSet::new();
    for enum_type in catalog.enums() {
        let folded = type_shape(&enum_type.name).element;
        if local.contains(&folded) {
            names.insert(unqualified(&folded).to_string());
        }
        names.insert(folded);
    }
    names
}

pub(super) fn matches_enum(element: &str, keys: &BTreeSet<String>) -> bool {
    keys.contains(element)
}

fn strip_arrays(input: &str) -> (&str, u32) {
    let mut end = input.len();
    let mut depth = 0;
    while end >= 2 && input[..end].ends_with("[]") {
        end -= 2;
        depth += 1;
    }
    (input[..end].trim_end(), depth)
}

fn strip_pg_catalog(input: &str) -> &str {
    let prefix = "pg_catalog.";
    if input
        .get(..prefix.len())
        .is_some_and(|head| head.eq_ignore_ascii_case(prefix))
    {
        &input[prefix.len()..]
    } else {
        input
    }
}

fn strip_typmods(input: &str) -> String {
    let mut out = String::new();
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '(' {
            let rest: String = chars.clone().collect();
            if let Some(len) = typmod_len(&rest) {
                for _ in 0..len {
                    chars.next();
                }
                continue;
            }
        }
        out.push(ch);
    }
    out
}

fn typmod_len(rest: &str) -> Option<usize> {
    let bytes = rest.as_bytes();
    let mut index = 0;
    if !bytes.first().is_some_and(|byte| byte.is_ascii_digit()) {
        return None;
    }
    while bytes.get(index).is_some_and(|byte| byte.is_ascii_digit()) {
        index += 1;
    }
    let mut comma = index;
    while bytes
        .get(comma)
        .is_some_and(|byte| byte.is_ascii_whitespace())
    {
        comma += 1;
    }
    if bytes.get(comma) == Some(&b',') {
        comma += 1;
        while bytes
            .get(comma)
            .is_some_and(|byte| byte.is_ascii_whitespace())
        {
            comma += 1;
        }
        if bytes.get(comma) == Some(&b'-') {
            comma += 1;
        }
        if !bytes.get(comma).is_some_and(|byte| byte.is_ascii_digit()) {
            return None;
        }
        while bytes.get(comma).is_some_and(|byte| byte.is_ascii_digit()) {
            comma += 1;
        }
        index = comma;
    }
    (bytes.get(index) == Some(&b')')).then_some(index + 1)
}

fn collapse_ws(input: &str) -> String {
    let mut out = String::new();
    let mut pending = false;
    for ch in input.chars() {
        if ch.is_whitespace() {
            pending = !out.is_empty();
            continue;
        }
        if pending {
            out.push(' ');
            pending = false;
        }
        out.push(ch);
    }
    out
}

fn fold_unquoted(input: &str) -> String {
    let mut out = String::new();
    let mut quoted = false;
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '"' {
            out.push('"');
            if quoted && chars.peek() == Some(&'"') {
                out.push('"');
                chars.next();
                continue;
            }
            quoted = !quoted;
            continue;
        }
        out.push(if quoted { ch } else { ch.to_ascii_lowercase() });
    }
    out
}

fn unqualified(name: &str) -> &str {
    name.rsplit_once('.').map(|(_, tail)| tail).unwrap_or(name)
}

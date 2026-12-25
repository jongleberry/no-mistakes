use super::{builtins, text::Policy};
use no_mistakes_postgres_engine::SchemaCatalog;
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct TypeShape {
    pub(super) element: String,
    pub(super) depth: u32,
}

pub(super) fn type_shape(data_type: &str) -> TypeShape {
    let (base, depth) = strip_arrays(data_type.trim());
    TypeShape {
        element: normalize_element(strip_pg_catalog(base)),
        depth,
    }
}

pub(super) fn is_scalar_text(data_type: &str) -> bool {
    let shape = type_shape(data_type);
    shape.depth == 0
        && matches!(
            shape.element.as_str(),
            "bpchar" | "char" | "character" | "character varying" | "text" | "varchar"
        )
}

pub(super) fn is_scalar_uuid(data_type: &str) -> bool {
    let shape = type_shape(data_type);
    shape.depth == 0 && shape.element == "uuid"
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

/// False only for a built-in type or an enum that cannot hold a JSON document.
/// A domain or a composite type may be made of one.
pub(crate) fn may_hold_json(data_type: &str, enums: &BTreeSet<String>) -> bool {
    let element = type_shape(data_type).element;
    matches!(element.as_str(), "json" | "jsonb")
        || !(builtins::is_builtin(&element) || matches_enum(&element, enums))
}

pub(crate) fn enum_keys(catalog: &SchemaCatalog) -> BTreeSet<String> {
    let local = catalog
        .schema_enums()
        .map(|enum_type| type_shape(&enum_type.name).element)
        .collect::<BTreeSet<_>>();
    let mut names = BTreeSet::new();
    for enum_type in catalog.enums() {
        let folded = type_shape(&enum_type.name).element;
        if local.contains(&folded) {
            names.insert(unqualified_name(&folded));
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

fn normalize_element(input: &str) -> String {
    let mut out = String::new();
    let mut quoted = false;
    let mut pending_space = false;
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '"' {
            push_space(&mut out, &mut pending_space);
            out.push('"');
            if quoted && chars.peek() == Some(&'"') {
                out.push('"');
                chars.next();
            } else {
                quoted = !quoted;
            }
            continue;
        }
        if quoted {
            out.push(ch);
            continue;
        }
        if ch.is_whitespace() {
            pending_space = !out.is_empty();
            continue;
        }
        if ch == '(' {
            let rest: String = chars.clone().collect();
            if let Some(len) = typmod_len(&rest) {
                for _ in 0..len {
                    chars.next();
                }
                continue;
            }
        }
        push_space(&mut out, &mut pending_space);
        out.push(ch.to_ascii_lowercase());
    }
    out
}

fn push_space(out: &mut String, pending_space: &mut bool) {
    if *pending_space {
        out.push(' ');
        *pending_space = false;
    }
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

fn unqualified_name(name: &str) -> String {
    no_mistakes_postgres_sql::sql_names::parts(name)
        .pop()
        .unwrap_or_default()
}

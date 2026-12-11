use super::ident_key;
use sqlparser::ast::{ObjectName, ObjectNamePart};

pub fn parse_relation_identity(value: &str) -> Option<String> {
    let dialect = sqlparser::dialect::PostgreSqlDialect {};
    let mut parser = sqlparser::parser::Parser::new(&dialect)
        .try_with_sql(value)
        .ok()?;
    let name = parser.parse_object_name(false).ok()?;
    matches!(parser.peek_token().token, sqlparser::tokenizer::Token::EOF)
        .then(|| object_name_identity(&name))
}

pub fn object_name_identity(name: &ObjectName) -> String {
    name.0
        .iter()
        .filter_map(|part| match part {
            ObjectNamePart::Identifier(ident) => Some(relation_part_key(&ident_key(ident))),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join(".")
}

/// Compare a stored catalog name with a SQL name normalized by `object_name_identity`.
/// Catalog snapshots can encode names with PostgreSQL's quote_ident.
pub fn catalog_name_key(stored: &str) -> String {
    stored
        .starts_with('"')
        .then(|| parse_relation_identity(stored))
        .flatten()
        .unwrap_or_else(|| relation_part_key(stored))
}

pub fn relation_part_key(value: &str) -> String {
    if value.contains(['.', '"'])
        || value
            .chars()
            .any(|character| character.is_ascii_uppercase())
    {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

/// `pg_temp` or a session's `pg_temp_<n>` schema.
pub fn is_temporary_schema(schema: &str) -> bool {
    schema == "pg_temp"
        || schema.strip_prefix("pg_temp_").is_some_and(|suffix| {
            !suffix.is_empty() && suffix.bytes().all(|byte| byte.is_ascii_digit())
        })
}

/// PostgreSQL stores identifiers in at most 63 bytes (NAMEDATALEN - 1), cut at a
/// character boundary.
pub fn truncate_identifier(mut value: String) -> String {
    value.truncate(stored_identifier(&value).len());
    value
}

pub(crate) fn stored_identifier(value: &str) -> &str {
    let mut end = value.len().min(63);
    while !value.is_char_boundary(end) {
        end -= 1;
    }
    &value[..end]
}

pub fn relation_suffix_key(value: &str) -> &str {
    let mut quoted = false;
    let mut start = 0;
    for (index, character) in value.char_indices() {
        if character == '"' {
            quoted = !quoted;
        }
        if character == '.' && !quoted {
            start = index + 1;
        }
    }
    &value[start..]
}

pub fn relation_suffix_name(value: &str) -> String {
    let suffix = relation_suffix_key(value);
    if suffix.starts_with('"') && suffix.ends_with('"') {
        suffix[1..suffix.len() - 1].replace("\"\"", "\"")
    } else {
        suffix.to_string()
    }
}

/// Resolve an already canonical key, retaining absent external relations.
pub fn resolve_relation_key<'a>(keys: impl Iterator<Item = &'a str>, key: &str) -> Option<String> {
    let keys: Vec<_> = keys.collect();
    if relation_suffix_key(key) == key {
        let temporary = format!("pg_temp.{key}");
        if keys.contains(&temporary.as_str()) {
            return Some(temporary);
        }
    }
    if keys.contains(&key) {
        return Some(key.to_string());
    }
    if relation_suffix_key(key) == key {
        let mut candidates = keys
            .into_iter()
            .filter(|candidate| relation_suffix_key(candidate) == key);
        if let Some(candidate) = candidates.next() {
            return candidates.next().is_none().then(|| candidate.to_string());
        }
    }
    Some(key.to_string())
}

/// Resolve a target relation key against live tables, letting a qualified statement
/// target an unqualified `CREATE TABLE` whose schema is still open.
pub fn resolve_live_relation_key(
    keys: &[&str],
    can_qualify_unqualified: impl FnOnce(&str) -> bool,
    key: &str,
    unqualified: &str,
) -> Option<String> {
    let base = relation_part_key(unqualified);
    if key != base
        && !key.starts_with("pg_temp.")
        && !keys.contains(&key)
        && can_qualify_unqualified(&base)
    {
        return Some(base);
    }
    resolve_relation_key(keys.iter().copied(), key)
}

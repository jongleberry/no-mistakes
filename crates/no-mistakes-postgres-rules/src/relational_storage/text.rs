use super::RULE_ID;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Policy {
    UuidArray,
    Unknown(String),
    Identifier(String),
    SharedPrimaryKey,
    CompositePrimaryKey { needs_reference: bool },
    Json(String),
}

pub(super) fn policy_text(policy: &Policy, custom: Option<&str>) -> String {
    if let Some(custom) = custom.filter(|text| !text.trim().is_empty()) {
        return custom.to_string();
    }
    match policy {
        Policy::UuidArray => "column is a uuid[] array; model each reference as a child row with a foreign key".to_string(),
        Policy::Unknown(data_type) => format!("column type {data_type} is not a built-in PostgreSQL type, a catalog enum, or an allowedTypes entry"),
        Policy::Identifier(type_name) => format!("column is a {type_name} identifier with no foreign key; add a foreign key, or list it under opaqueIds or aliases with a reason"),
        Policy::SharedPrimaryKey => "column is a sole uuid primary key with no foreign key and no generator (identity, uuidv7(), gen_random_uuid()); add a foreign key, add a generator, or list it under sharedPrimaryKeys with a reason".to_string(),
        Policy::CompositePrimaryKey { needs_reference: true } => "column is a composite primary key member with no foreign key, and checkGeneratedCompositePrimaryKeys does not accept a uuidv7() or gen_random_uuid() default in its place; add a foreign key, or list it under compositePrimaryKeys with a reason if it is the row's own id".to_string(),
        Policy::CompositePrimaryKey { needs_reference: false } => "column is a composite primary key member with no foreign key and no generator (identity, uuidv7(), gen_random_uuid()); add a foreign key, add a generator if it is the row's own id, or list it under compositePrimaryKeys with a reason".to_string(),
        Policy::Json(type_name) => format!("column is {type_name} and is not listed in opaqueJson with a reason"),
    }
}

pub(super) fn stale_message(path: &str, list: &str, label: &str) -> String {
    format!("{path}: stale {RULE_ID} {list} entry: {label}")
}

pub(super) fn mismatch_text(object: &str, detail: Option<&str>) -> String {
    match detail {
        Some(detail) => format!("alias entry {object}: {detail}"),
        None => format!("alias entry {object} is not a generated foreign-key or self-root alias"),
    }
}

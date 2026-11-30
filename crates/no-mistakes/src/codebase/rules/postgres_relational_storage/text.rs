use super::{types::Policy, RULE_ID};

pub(super) fn policy_text(policy: &Policy, custom: Option<&str>) -> String {
    if let Some(custom) = custom.filter(|text| !text.trim().is_empty()) {
        return custom.to_string();
    }
    match policy {
        Policy::UuidArray => "column is a uuid[] array; model each reference as a child row with a foreign key".to_string(),
        Policy::Unknown(data_type) => format!("column type {data_type} is not a built-in PostgreSQL type, a catalog enum, or an allowedTypes entry"),
        Policy::Identifier(type_name) => format!("column is a {type_name} identifier with no foreign key; add a foreign key, or list it under opaqueIds or aliases with a reason"),
        Policy::Json(type_name) => format!("column is {type_name} and is not listed in opaqueJson with a reason"),
    }
}

pub(super) fn stale_message(path: &str, list: &str, object: &str) -> String {
    format!("{path}: stale {RULE_ID} {list} entry: {object}")
}

pub(super) fn mismatch_text(object: &str) -> String {
    format!("alias entry {object} is not a generated foreign-key or self-root alias")
}

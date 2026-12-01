pub(super) use super::super::postgres_function_name::{last_identifier, normalize_function_name};

use no_mistakes_postgres_sql::idents::{parse_relation_identity, relation_suffix_key};
use std::collections::BTreeSet;

pub(super) fn has_name(names: &BTreeSet<String>, target: &str) -> bool {
    let normalized = target
        .contains('"')
        .then(|| parse_relation_identity(target))
        .flatten();
    let target = normalized.as_deref().unwrap_or(target);
    names.iter().any(|name| {
        let name_suffix = relation_suffix_key(name);
        let target_suffix = relation_suffix_key(target);
        name == target
            || (name_suffix == target_suffix && (name_suffix == name || target_suffix == target))
    })
}

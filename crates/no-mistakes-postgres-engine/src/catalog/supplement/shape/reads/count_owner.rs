use super::{Bindings, SqlCatalogUsage};
use crate::catalog::{count_owners, names::split_name};
use sqlparser::ast::Query;
use std::collections::BTreeSet;

pub(super) fn wildcard_reads(
    usage: &SqlCatalogUsage,
    schema: &str,
    bindings: &Bindings<'_>,
) -> BTreeSet<(String, String)> {
    usage
        .wildcard_relations
        .iter()
        .map(|source| {
            let (owner, name) = split_name(source);
            let owner = owner.unwrap_or_else(|| {
                bindings
                    .schemas
                    .get(name.as_str())
                    .copied()
                    .unwrap_or(schema)
                    .to_owned()
            });
            let key = (owner, name);
            bindings.renames.get(&key).cloned().unwrap_or(key)
        })
        .collect()
}

pub(super) fn count_owner_safe(
    authored: &Query,
    observed: &Query,
    schema: &str,
    bindings: &Bindings<'_>,
    direct_columns: Option<&BTreeSet<String>>,
) -> bool {
    match (
        count_owners::grouped_count_equivalent(authored),
        count_owners::grouped_count_equivalent(observed),
    ) {
        (Some((authored_table, authored_key)), Some((observed_table, observed_key))) => {
            same_table(&authored_table, &observed_table, schema, bindings)
                && (authored_key == observed_key
                    || direct_columns
                        .is_some_and(|cols| cols.len() == 1 && cols.contains(&observed_key)))
        }
        (None, None) => true,
        _ => false,
    }
}

fn same_table(authored: &str, observed: &str, schema: &str, bindings: &Bindings<'_>) -> bool {
    let resolve = |raw: &str, apply_bindings: bool| {
        let (owner, name) = split_name(raw);
        let owner = owner.unwrap_or_else(|| {
            if apply_bindings {
                bindings
                    .schemas
                    .get(name.as_str())
                    .copied()
                    .unwrap_or(schema)
                    .to_owned()
            } else {
                schema.to_owned()
            }
        });
        let key = (owner, name);
        if apply_bindings {
            bindings.renames.get(&key).cloned().unwrap_or(key)
        } else {
            key
        }
    };
    resolve(authored, true) == resolve(observed, false)
}

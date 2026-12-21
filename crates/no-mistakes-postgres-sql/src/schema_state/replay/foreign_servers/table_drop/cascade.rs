use super::super::super::{resolve, SchemaProvenance, SchemaState};
use crate::schema_state::{
    may_name_generated_array, SchemaColumn, SchemaCoverageCategory as Cat, SchemaRelation,
};
use std::collections::BTreeSet;

pub(super) fn invalidate_referencing_foreign_keys(
    state: &mut SchemaState,
    targets: &BTreeSet<(String, String)>,
    reason: &str,
    provenance: &SchemaProvenance,
) {
    let affected: Vec<_> = state
        .relations
        .iter()
        .filter(|(_, rel)| {
            rel.foreign_keys.values().any(|fk| {
                targets.iter().any(|(schema, table)| {
                    fk.referenced_schema == *schema && fk.referenced_table == *table
                })
            })
        })
        .map(|(key, rel)| {
            (
                key.clone(),
                primary_key_survives_cascade(state, rel, targets),
            )
        })
        .collect();
    for (key, keep_pk) in affected {
        if keep_pk {
            resolve::mark_non_primary_constraint_gap(state, key, reason, provenance);
        } else {
            resolve::mark_resolved_gap(state, key, &[Cat::Constraints], reason, provenance);
        }
    }
}

pub(super) fn invalidate_row_type_columns(
    state: &mut SchemaState,
    targets: &BTreeSet<(String, String)>,
    reason: &str,
    provenance: &SchemaProvenance,
) {
    let affected: Vec<_> = state
        .relations
        .iter()
        .filter(|(_, rel)| {
            rel.columns
                .iter()
                .any(|col| column_matches_row_targets(col, targets))
        })
        .map(|(key, _)| key.clone())
        .collect();
    for key in affected {
        resolve::mark_resolved_gap(
            state,
            key,
            &[Cat::Columns, Cat::Constraints, Cat::Indexes],
            reason,
            provenance,
        );
    }
}

fn column_matches_row_targets(col: &SchemaColumn, targets: &BTreeSet<(String, String)>) -> bool {
    if col.catalog_builtin || col.enum_type.is_some() || col.domain_type.is_some() {
        return false;
    }
    if let Some(row_type) = &col.row_type {
        return targets.contains(row_type);
    }
    row_type_matches_targets(col.data_type.trim().trim_end_matches("[]").trim(), targets)
}

fn primary_key_survives_cascade(
    state: &SchemaState,
    rel: &SchemaRelation,
    targets: &BTreeSet<(String, String)>,
) -> bool {
    if !rel.coverage.columns.is_proven() || !rel.coverage.primary_key_proven() {
        return false;
    }
    let Some(pk) = &rel.primary_key else {
        return false;
    };
    pk.columns.iter().all(|name| {
        rel.columns
            .iter()
            .find(|col| col.name == *name)
            .is_some_and(|col| column_survives_table_cascade(state, col, targets))
    })
}

fn column_survives_table_cascade(
    state: &SchemaState,
    col: &SchemaColumn,
    targets: &BTreeSet<(String, String)>,
) -> bool {
    if col.type_uncertainty.is_some() || col.generated_ast.is_some() {
        return false;
    }
    if col.catalog_builtin || col.enum_type.is_some() {
        return true;
    }
    col.domain_type
        .as_deref()
        .is_some_and(|domain| domain_survives_table_cascade(state, domain, targets))
}

fn domain_survives_table_cascade(
    state: &SchemaState,
    domain_type: &str,
    targets: &BTreeSet<(String, String)>,
) -> bool {
    let bare = domain_type.trim().trim_end_matches("[]").trim();
    let parts = crate::decoded_parts(bare);
    let [schema, name] = parts.as_slice() else {
        return false;
    };
    let mut current = (schema.clone(), name.clone());
    let mut seen = BTreeSet::new();
    while seen.insert(current.clone()) {
        if state.domains.get(&current) != Some(&true)
            || state.uncertain_domains.contains(&current)
            || state.domain_base_candidates.contains_key(&current)
        {
            return false;
        }
        let Some(underlying_type) = state.domain_bases.get(&current) else {
            return true;
        };
        if state.domains.contains_key(underlying_type) {
            current = underlying_type.clone();
            continue;
        }
        return !targets.contains(underlying_type) && state.enums.contains_key(underlying_type);
    }
    false
}

fn row_type_matches_targets(base: &str, targets: &BTreeSet<(String, String)>) -> bool {
    match crate::decoded_parts(base).as_slice() {
        [name] => targets
            .iter()
            .any(|(_, table)| table == name || may_name_generated_array(name, table)),
        [.., schema, name] => targets.iter().any(|(owner, table)| {
            owner == schema && (table == name || may_name_generated_array(name, table))
        }),
        [] => false,
    }
}

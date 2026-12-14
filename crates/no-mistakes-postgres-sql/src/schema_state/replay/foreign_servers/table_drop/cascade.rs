use super::super::super::{resolve, SchemaProvenance, SchemaState};
use crate::schema_state::pg_type::{is_builtin_format_type, is_catalog_builtin_type_name};
use crate::schema_state::{SchemaColumn, SchemaCoverageCategory as Cat, SchemaRelation};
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
        .map(|(key, rel)| (key.clone(), primary_key_survives_cascade(rel, targets)))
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
            rel.columns.iter().any(|col| {
                col.enum_type.is_none()
                    && !col.catalog_text
                    && !col.data_type.starts_with("pg_catalog.")
                    && row_type_matches_targets(
                        col.data_type.trim().trim_end_matches("[]").trim(),
                        targets,
                    )
            })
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

fn primary_key_survives_cascade(
    rel: &SchemaRelation,
    targets: &BTreeSet<(String, String)>,
) -> bool {
    if !rel.coverage.columns.is_proven() {
        return false;
    }
    let Some(pk) = &rel.primary_key else {
        return false;
    };
    pk.columns.iter().all(|name| {
        rel.columns
            .iter()
            .find(|col| col.name == *name)
            .is_some_and(|col| column_survives_table_cascade(col, targets))
    })
}

fn column_survives_table_cascade(col: &SchemaColumn, targets: &BTreeSet<(String, String)>) -> bool {
    if col.type_uncertainty.is_some() || col.domain_type.is_some() || col.generated_ast.is_some() {
        return false;
    }
    if col.enum_type.is_some() {
        return true;
    }
    let base = col.data_type.trim().trim_end_matches("[]").trim();
    let builtin = is_builtin_format_type(base)
        || base
            .strip_prefix("pg_catalog.")
            .is_some_and(|rest| is_builtin_format_type(rest) || is_catalog_builtin_type_name(rest));
    builtin && !row_type_matches_targets(base, targets)
}

fn row_type_matches_targets(base: &str, targets: &BTreeSet<(String, String)>) -> bool {
    match crate::decoded_parts(base).as_slice() {
        [name] => targets.iter().any(|(_, table)| table == name),
        [.., schema, name] => targets.contains(&(schema.clone(), name.clone())),
        [] => false,
    }
}

use super::super::table::Comparison;
use super::super::CatalogConflict;
use super::ObjectOverlay;
use crate::catalog::from_state::format_scoped_reference;
use crate::catalog::names;
use crate::catalog::snapshot::Snapshot;
use no_mistakes_postgres_sql::SchemaState;
use std::collections::BTreeSet;

pub(super) fn reconcile(
    state: &SchemaState,
    scope: Option<&str>,
    sql: &mut Snapshot,
    source: &mut Snapshot,
    conflicts: &mut Vec<CatalogConflict>,
    skipped_objects: &mut super::super::skip::SkippedObjects,
    overlay: &mut ObjectOverlay,
) {
    let imported = imported_enums(state, scope);
    for ((owner, name), entry) in &state.enums {
        let imported = imported.contains(&(owner.clone(), name.clone()));
        if sql
            .schema
            .as_deref()
            .is_some_and(|selected| owner != selected && !imported)
            || scope.is_some_and(|selected| owner != selected && !imported)
        {
            continue;
        }
        let key = enum_key(owner, name, sql.schema.as_deref());
        let Some(baseline) = sql.enums.get_mut(&key) else {
            continue;
        };
        let observed_key = enum_key(owner, name, scope);
        let candidate_key = if source.enums.contains_key(&observed_key) {
            observed_key
        } else {
            source
                .enums
                .keys()
                .find(|key| {
                    let (qualifier, bare) = names::split_name(key);
                    bare == *name
                        && match qualifier {
                            Some(actual) => actual == *owner,
                            None => scope == Some(owner.as_str()),
                        }
                })
                .cloned()
                .unwrap_or(observed_key)
        };
        let candidate = source.enums.remove(&candidate_key);
        let relation_name = enum_key(owner, name, None);
        let start = conflicts.len();
        let mut context = Comparison::new(relation_name, conflicts);
        context.record(
            ("enum", None),
            None,
            &entry.provenance,
            "presence",
            &true,
            &candidate.is_some(),
        );
        if let Some(candidate) = candidate.as_ref() {
            context.record(
                ("enum", None),
                None,
                &entry.provenance,
                "values",
                &baseline.values,
                &candidate.values,
            );
        }
        if start != context.conflicts_len() {
            skipped_objects.record_object("enums", &key);
            overlay.enums.insert(key.clone(), candidate);
        }
    }
}

fn enum_key(owner: &str, name: &str, schema: Option<&str>) -> String {
    format_scoped_reference(owner, name, schema)
}

fn imported_enums(state: &SchemaState, schema: Option<&str>) -> BTreeSet<(String, String)> {
    state
        .relations
        .values()
        .filter(|relation| schema.is_none_or(|schema| schema == relation.schema))
        .filter(|relation| relation.view.is_none())
        .filter(|relation| relation.coverage.columns.is_proven())
        .flat_map(|relation| {
            relation
                .columns
                .iter()
                .filter_map(|column| column.enum_type.clone())
        })
        .collect()
}

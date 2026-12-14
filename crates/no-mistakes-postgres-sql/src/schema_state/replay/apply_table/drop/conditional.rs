use super::{invalidate_possible_dependents, resolve, BTreeSet};
use crate::schema_state::{
    SchemaCoverageCategory, SchemaProvenance, SchemaRelationKind, SchemaState, SqlQualifiedName,
};

pub(in crate::schema_state::replay) fn record_conditional_drop(
    state: &mut SchemaState,
    ctx: &mut super::super::super::columns::ReplayContext,
    table: &SqlQualifiedName,
    temporary_may_be_absent: bool,
    categories: &[SchemaCoverageCategory],
    reason: &str,
    provenance: &SchemaProvenance,
) {
    let candidates = super::super::super::possible_tables::bindings_with_temporary_presence(
        state,
        table,
        temporary_may_be_absent,
    );
    if candidates.is_empty() {
        resolve::apply_scoped_opaque(state, table, categories, reason, provenance);
        return;
    }
    let affected = super::dependencies::possible_partition_descendants(state, candidates);
    for key in affected {
        if let Some(relation) = state.relations.get(&key) {
            if matches!(
                relation.kind,
                SchemaRelationKind::Table | SchemaRelationKind::PartitionedTable
            ) {
                if key.0 == "pg_temp" || relation.temporary {
                    ctx.uncertain_temp_names.insert(key.1.clone());
                }
                state.possibly_removed_tables.insert(key.clone());
            }
        }
        let target = SqlQualifiedName {
            schema: Some(key.0),
            name: key.1,
        };
        resolve::apply_scoped_opaque(state, &target, categories, reason, provenance);
    }
}

/// Drop only statements tied to the removed identities. Other targets retain their gaps.
pub(super) fn retire_gaps(state: &mut SchemaState, dropped: &BTreeSet<(String, String)>) {
    if !state.opaque_statements.is_empty() {
        state.retain_opaque_statements(|gap| {
            gap.target
                .as_ref()
                .is_none_or(|target| !dropped.contains(target))
        });
    }
}

pub(in crate::schema_state::replay) fn retire_absent_table(
    state: &mut SchemaState,
    key: (String, String),
    provenance: &SchemaProvenance,
) {
    state.possible_tables.remove(&key);
    state.possible_creation_kinds.remove(&key);
    retire_gaps(state, &BTreeSet::from([key.clone()]));
    if key.0 != "pg_temp" {
        state.dropped_tables.insert(key, provenance.clone());
    }
}

pub(in crate::schema_state::replay) fn mark_possible_drop(
    state: &mut SchemaState,
    key: (String, String),
    cascade: bool,
    reason: &str,
    provenance: &SchemaProvenance,
) {
    let descendants = resolve::drop_descendant_closure(state, vec![key], cascade);
    let targets: Vec<_> = descendants
        .dropped
        .into_iter()
        .chain(descendants.uncertain)
        .collect();
    state
        .possibly_removed_tables
        .extend(targets.iter().cloned());
    invalidate_possible_dependents(state, &targets, cascade, reason, provenance);
}

pub(super) fn retire_unreplayed_drop(
    state: &mut SchemaState,
    key: (String, String),
    cascade: bool,
    provenance: &SchemaProvenance,
) {
    let known_alternative = state.possible_tables.contains_key(&key);
    retire_absent_table(state, key.clone(), provenance);
    if cascade && known_alternative {
        let mut partial = BTreeSet::new();
        let exhausted = super::uncertain::remove_replacements_of_dropped_parents(
            state,
            &BTreeSet::from([key]),
            true,
            &mut partial,
        );
        super::drop_resolved_keys(state, exhausted, true, &BTreeSet::new(), provenance, false);
    }
}

use super::super::{apply_table, auxiliary, dependencies, resolve, SchemaProvenance, SchemaState};
use crate::schema_state::{
    ForeignServerUncertainty, SchemaCoverageCategory as Cat, SchemaRelation, SchemaRelationKind,
    SqlQualifiedName,
};
use std::collections::{BTreeMap, BTreeSet};

pub(in crate::schema_state::replay) fn mark_possible_table_drop(
    state: &mut SchemaState,
    table: &SqlQualifiedName,
    if_exists: bool,
    cascade: bool,
    foreign: bool,
    provenance: &SchemaProvenance,
) {
    let Some(key) = resolve::relation_key(state, table) else {
        if !foreign && cascade {
            mark_possible_unknown_cascade(state, table, if_exists, provenance);
        }
        return;
    };
    if foreign != (state.relations[&key].kind == SchemaRelationKind::ForeignTable) {
        return;
    }
    let reason = if foreign {
        "conditional DROP FOREIGN TABLE may remove this relation"
    } else {
        "conditional DROP TABLE may remove this relation"
    };
    let descendants = resolve::drop_descendant_closure(state, vec![key], cascade);
    let mut possible = descendants.dropped;
    possible.extend(descendants.uncertain);
    for key in &possible {
        let relation = state.relations.get_mut(key).expect("known relation");
        relation.mark_possible_removal(reason, provenance);
        for category in Cat::ALL
            .into_iter()
            .filter(|category| *category != Cat::Partitions)
        {
            relation.mark_unknown(category, reason, provenance);
        }
        if !foreign {
            resolve::record_query_catalog_gap(state, key.clone(), &Cat::ALL, reason, provenance);
        }
    }
    if cascade {
        let peers: Vec<_> = possible
            .iter()
            .filter_map(|key| state.relations[key].rename_peer().cloned())
            .collect();
        possible.extend(peers);
        let possible_set: BTreeSet<_> = possible.iter().cloned().collect();
        invalidate_referencing_foreign_keys(state, &possible_set, reason, provenance);
        dependencies::invalidate_possible_relation_dependencies(state, &possible_set, provenance);
        auxiliary::invalidate_possible_relation_removals(
            state, &possible, true, reason, provenance,
        );
    }
}

fn invalidate_referencing_foreign_keys(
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
        .map(|(key, _)| key.clone())
        .collect();
    for key in affected {
        resolve::mark_non_primary_constraint_gap(state, key, reason, provenance);
    }
}

fn mark_possible_unknown_cascade(
    state: &mut SchemaState,
    table: &SqlQualifiedName,
    if_exists: bool,
    provenance: &SchemaProvenance,
) {
    let excluded_fresh_schema = table
        .schema
        .as_deref()
        .is_some_and(|schema| state.fresh_schema_excludes_type(schema, &table.name));
    let target_may_exist = (state.has_relation_opacity()
        && !excluded_fresh_schema
        && !apply_table::is_proven_absent(state, table))
        || resolve::may_drop_commented_table(state, table);
    if !if_exists || target_may_exist {
        resolve::apply_opaque(
            state,
            None,
            &Cat::ALL,
            "conditional DROP TABLE CASCADE on unknown target",
            provenance,
        );
        auxiliary::invalidate_view_candidates(state, table, provenance);
    }
}

pub(super) fn drop_server_tables(
    state: &mut SchemaState,
    tables: Vec<(String, String)>,
    provenance: &SchemaProvenance,
) {
    let replacements: Vec<_> = tables
        .iter()
        .filter_map(|key| {
            let candidates = &mut state
                .relations
                .get_mut(key)
                .expect("drop target")
                .possible_replacements;
            (!candidates.is_empty()).then(|| (key.clone(), std::mem::take(candidates)))
        })
        .collect();
    let replacement_keys = replacements.iter().map(|(key, _)| key.clone()).collect();
    apply_table::drop_resolved_keys(state, tables, true, &replacement_keys, provenance, false);
    for (key, candidates) in replacements {
        let mut replacement =
            apply_table::empty_relation(key.clone(), SchemaRelationKind::Table, provenance);
        replacement.possible_replacements = candidates;
        replacement.replacement_only = true;
        replacement.refresh_replacement_parents();
        let reason = "a same-name replacement may survive the foreign server cascade";
        replacement.mark_possible_removal(reason, provenance);
        for category in Cat::ALL
            .into_iter()
            .filter(|category| *category != Cat::Partitions)
        {
            replacement.mark_unknown(category, reason, provenance);
        }
        state.dropped_tables.remove(&key);
        state.possibly_removed_tables.insert(key.clone());
        resolve::record_query_catalog_gap(state, key.clone(), &Cat::ALL, reason, provenance);
        state.relations.insert(key, replacement);
    }
}

pub(super) fn remove_definite_server_replacements(
    relation: &mut SchemaRelation,
    servers: &BTreeSet<String>,
    uncertain: &BTreeMap<String, ForeignServerUncertainty>,
) -> bool {
    let before = relation.possible_replacements.len();
    relation.possible_replacements.retain(|replacement| {
        replacement
            .foreign_server
            .as_ref()
            .is_none_or(|server| !servers.contains(server) || uncertain.contains_key(server))
    });
    if relation.possible_replacements.len() != before {
        relation.possibly_absent = true;
        relation.refresh_replacement_parents();
    }
    relation.replacement_only && relation.possible_replacements.is_empty()
}

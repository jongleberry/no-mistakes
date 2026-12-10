use super::super::{apply_table, auxiliary, resolve, SchemaProvenance, SchemaState};
use crate::schema_state::{SchemaCoverageCategory as Cat, SchemaRelationKind, SqlQualifiedName};

pub(in crate::schema_state::replay) fn mark_possible_table_drop(
    state: &mut SchemaState,
    table: &SqlQualifiedName,
    cascade: bool,
    foreign: bool,
    provenance: &SchemaProvenance,
) {
    let Some(key) = resolve::relation_key(state, table) else {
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
    }
    if cascade {
        auxiliary::invalidate_possible_relation_removals(
            state, &possible, true, reason, provenance,
        );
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
            let parents = &state.relations[key].possible_replacement_parents;
            (!parents.is_empty()).then(|| (key.clone(), parents.clone()))
        })
        .collect();
    apply_table::drop_resolved_keys(state, tables, true, provenance);
    for (key, mut parents) in replacements {
        parents.retain(|parent| state.relations.contains_key(parent));
        let mut replacement =
            apply_table::empty_relation(key.clone(), SchemaRelationKind::Table, provenance);
        replacement.possible_replacement_parents = parents;
        let reason = "a same-name replacement may survive the foreign server cascade";
        replacement.mark_possible_removal(reason, provenance);
        for category in Cat::ALL
            .into_iter()
            .filter(|category| *category != Cat::Partitions)
        {
            replacement.mark_unknown(category, reason, provenance);
        }
        state.dropped_tables.remove(&key);
        state.relations.insert(key, replacement);
    }
}

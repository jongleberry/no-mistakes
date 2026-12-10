use super::super::{auxiliary, resolve, SchemaProvenance, SchemaState};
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

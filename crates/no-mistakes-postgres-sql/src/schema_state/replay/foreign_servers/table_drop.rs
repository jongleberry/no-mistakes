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
    let relation = state.relations.get_mut(&key).expect("resolved drop target");
    if foreign != (relation.kind == SchemaRelationKind::ForeignTable) {
        return;
    }
    let reason = if foreign {
        "conditional DROP FOREIGN TABLE may remove this relation"
    } else {
        "conditional DROP TABLE may remove this relation"
    };
    for category in Cat::ALL {
        if category == Cat::Partitions {
            relation
                .coverage
                .mark_possible_partition_removal(reason, provenance);
        } else {
            relation.mark_unknown(category, reason, provenance);
        }
    }
    if cascade {
        auxiliary::invalidate_possible_relation_removals(state, &[key], true, reason, provenance);
    }
}

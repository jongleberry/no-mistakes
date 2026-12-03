use super::{resolve, Cat, RelationKey, SchemaProvenance, SchemaState, SqlQualifiedName};

pub(in crate::schema_state::replay::alter) fn set_inheritance(
    state: &mut SchemaState,
    child: RelationKey,
    parent: &SqlQualifiedName,
    inherit: bool,
    provenance: &SchemaProvenance,
) {
    let Some(parent) = resolve::relation_key(state, parent) else {
        let relation = state
            .relations
            .get_mut(&child)
            .expect("existing mutation target");
        relation.coverage.mark_unknown(
            Cat::Partitions,
            "inheritance parent cannot be resolved",
            provenance,
        );
        return;
    };
    let (parent_columns, parent_checks) = {
        let relation = &state.relations[&parent];
        (
            relation
                .columns
                .iter()
                .map(|column| column.name.clone())
                .collect::<std::collections::BTreeSet<_>>(),
            relation
                .check_constraints
                .values()
                .filter(|check| !check.no_inherit)
                .map(|check| check.name.clone())
                .collect::<std::collections::BTreeSet<_>>(),
        )
    };
    let relation = state
        .relations
        .get_mut(&child)
        .expect("existing mutation target");
    if inherit == relation.inherited_from.contains(&parent) {
        return;
    }
    if inherit {
        relation.inherited_from.push(parent);
    } else {
        relation
            .inherited_from
            .retain(|candidate| candidate != &parent);
    }
    for column in &mut relation.columns {
        if parent_columns.contains(&column.name) {
            update_inheritance(&mut column.inheritance_count, &mut column.local, inherit);
        }
    }
    for check in relation.check_constraints.values_mut() {
        if parent_checks.contains(&check.name) {
            update_inheritance(&mut check.inheritance_count, &mut check.local, inherit);
        }
    }
}

fn update_inheritance(count: &mut usize, local: &mut bool, inherit: bool) {
    if inherit {
        *count += 1;
    } else {
        *count = count.saturating_sub(1);
        *local |= *count == 0;
    }
}

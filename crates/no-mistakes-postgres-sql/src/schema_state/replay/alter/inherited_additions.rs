use super::RelationKey;
use crate::schema_state::{
    SchemaCheckConstraint, SchemaColumn, SchemaCoverageCategory as Cat, SchemaProvenance,
    SchemaState,
};
use std::collections::{BTreeMap, BTreeSet};

type InheritanceChildren = BTreeMap<RelationKey, Vec<RelationKey>>;

pub(in crate::schema_state::replay) fn add_column(
    state: &mut SchemaState,
    root: &RelationKey,
    column: SchemaColumn,
) {
    let mut pending = vec![root.clone()];
    let children = children(state);
    while let Some(parent) = pending.pop() {
        for child in children.get(&parent).into_iter().flatten() {
            let relation = state.relations.get_mut(child).expect("known child");
            if let Some(existing) = relation
                .columns
                .iter_mut()
                .find(|existing| existing.name == column.name)
            {
                existing.inheritance_count += 1;
                if existing.data_type != column.data_type {
                    relation.coverage.mark_unknown(
                        Cat::Columns,
                        "inherited column type conflicts with child definition",
                        &column.provenance,
                    );
                }
            } else {
                let mut inherited = column.clone();
                inherited.local = false;
                inherited.local_not_null = false;
                inherited.inheritance_count = 1;
                if relation.partition_of.is_none() {
                    inherited.identity = None;
                }
                relation.columns.push(inherited);
                pending.push(child.clone());
            }
        }
    }
    if !column.nullable && !column.not_null_no_inherit {
        set_descendants_not_null(state, root, std::slice::from_ref(&column.name), &children);
    }
}

pub(in crate::schema_state::replay) fn propagate_not_null(
    state: &mut SchemaState,
    root: &RelationKey,
    columns: &[String],
) {
    let children = children(state);
    set_descendants_not_null(state, root, columns, &children);
}

fn set_descendants_not_null(
    state: &mut SchemaState,
    root: &RelationKey,
    columns: &[String],
    children: &InheritanceChildren,
) {
    let mut visited = BTreeSet::from([root]);
    let mut pending = vec![root];
    while let Some(parent) = pending.pop() {
        for child in children.get(parent).into_iter().flatten() {
            if visited.insert(child) {
                let relation = state.relations.get_mut(child).expect("known child");
                for column in &mut relation.columns {
                    if columns.contains(&column.name) {
                        column.nullable = false;
                    }
                }
                pending.push(child);
            }
        }
    }
}

pub(in crate::schema_state::replay) fn add_check(
    state: &mut SchemaState,
    root: &RelationKey,
    check: SchemaCheckConstraint,
    provenance: &SchemaProvenance,
) {
    let mut pending = vec![root.clone()];
    let children = children(state);
    while let Some(parent) = pending.pop() {
        for child in children.get(&parent).into_iter().flatten() {
            let relation = state.relations.get_mut(child).expect("known child");
            if let Some(existing) = relation.check_constraints.get_mut(&check.name) {
                if relation.partition_of.is_some() {
                    existing.local = false;
                    existing.inheritance_count = 1;
                } else {
                    existing.inheritance_count += 1;
                }
                if existing.definition != check.definition {
                    relation.coverage.mark_unknown(
                        Cat::Constraints,
                        "inherited CHECK conflicts with child definition",
                        provenance,
                    );
                }
            } else {
                let mut inherited = check.clone();
                inherited.local = false;
                inherited.inheritance_count = 1;
                relation
                    .check_constraints
                    .insert(inherited.name.clone(), inherited);
                pending.push(child.clone());
            }
        }
    }
}

fn children(state: &SchemaState) -> InheritanceChildren {
    let mut children = InheritanceChildren::new();
    for (key, relation) in &state.relations {
        for parent in relation.partition_of.iter().chain(&relation.inherited_from) {
            children
                .entry(parent.clone())
                .or_default()
                .push(key.clone());
        }
    }
    children
}

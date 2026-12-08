use super::{expressions, RelationKey};
use crate::schema_state::{SchemaProvenance, SchemaState};

pub(in crate::schema_state::replay) fn rename_relation(
    state: &mut SchemaState,
    old: RelationKey,
    name: &str,
    qualified: bool,
    provenance: &SchemaProvenance,
) {
    let mut relation = state.relations.remove(&old).expect("existing target");
    let new = (old.0.clone(), name.to_string());
    let kind = relation.kind;
    relation.name.clone_from(&new.1);
    for index in relation.indexes.values_mut() {
        expressions::render_index(index, &new);
    }
    if let Some(prev) = state.relations.insert(new.clone(), relation) {
        state.index_owners.remove_owner(&new, prev.indexes.keys());
    }
    state
        .index_owners
        .rename_owner(&old, &new, state.relations[&new].indexes.keys());
    super::super::apply_table::record_rename(state, &old, &new, kind, qualified, provenance);
    super::super::auxiliary::rename_relation_dependency(state, &old, &new, provenance);
    super::super::dependencies::invalidate_renamed_relation_expressions(
        state,
        old.clone(),
        provenance,
    );

    for relation in state.relations.values_mut() {
        for parent in relation
            .partition_of
            .iter_mut()
            .chain(&mut relation.inherited_from)
        {
            if *parent == old {
                parent.clone_from(&new);
            }
        }
        for fk in relation.foreign_keys.values_mut() {
            rename_qualified_relation(&fk.referenced_schema, &mut fk.referenced_table, &old, &new);
        }
        let linked_owners = relation
            .foreign_keys
            .values_mut()
            .filter_map(|fk| fk.partition_of.as_mut())
            .chain(
                relation
                    .indexes
                    .values_mut()
                    .filter_map(|index| index.partition_of.as_mut()),
            );
        for (schema, owner, _) in linked_owners {
            rename_qualified_relation(schema, owner, &old, &new);
        }
    }
    for (schema, owner, _) in state
        .sequences
        .values_mut()
        .filter_map(|sequence| sequence.owned_by.as_mut())
    {
        rename_qualified_relation(schema, owner, &old, &new);
    }
}

fn rename_qualified_relation(
    schema: &str,
    name: &mut String,
    old: &RelationKey,
    new: &RelationKey,
) {
    if schema == old.0 && *name == old.1 {
        name.clone_from(&new.1);
    }
}

use super::{expressions, RelationKey, SchemaProvenance, SchemaState};

pub(in crate::schema_state::replay) fn rename_relation(
    state: &mut SchemaState,
    old: RelationKey,
    name: &str,
    qualified: bool,
    provenance: &SchemaProvenance,
) {
    let new = (old.0.clone(), name.to_string());
    relocate_relation(state, old, new, qualified, provenance);
}

pub(super) fn relocate_relation(
    state: &mut SchemaState,
    old: RelationKey,
    new: RelationKey,
    qualified: bool,
    provenance: &SchemaProvenance,
) {
    let mut relation = state.relations.remove(&old).expect("existing target");
    state.sync_relation_namespace(&old);
    let kind = relation.kind;
    if relation.replacement_only {
        // Scoped query evidence must follow the replacement's identity and retain its replay step.
        for gap in &mut state.opaque_statements {
            if gap.target.as_ref() == Some(&old) {
                gap.target = Some(new.clone());
            }
        }
    }
    relation.schema.clone_from(&new.0);
    relation.name.clone_from(&new.1);
    for column in &mut relation.columns {
        column.last_binding_change = Some(Box::new(provenance.clone()));
    }
    for index in relation.indexes.values_mut() {
        expressions::render_index(index, &new);
    }
    state.relations.insert(new.clone(), relation);
    state.sync_relation_namespace(&new);
    super::super::apply_table::record_rename(state, &old, &new, kind, qualified, provenance);
    super::super::auxiliary::rename_relation_dependency(state, &old, &new, provenance);
    super::super::dependencies::invalidate_renamed_relation_expressions(
        state,
        old.clone(),
        provenance,
    );

    state.rename_possible_parent(&old, &new);
    let mut linked_children = Vec::new();
    for (child_key, relation) in &mut state.relations {
        let mut relinked = false;
        relation.rename_replacement_parent(&old, &new);
        for parent in relation
            .partition_of
            .iter_mut()
            .chain(&mut relation.inherited_from)
        {
            if *parent == old {
                parent.clone_from(&new);
                relinked = true;
            }
        }
        if relinked
            || relation
                .possible_replacements
                .iter()
                .any(|repl| repl.partition_of.as_ref() == Some(&new))
        {
            linked_children.push(child_key.clone());
        }
        for fk in relation.foreign_keys.values_mut() {
            rename_qualified_relation(
                &mut fk.referenced_schema,
                &mut fk.referenced_table,
                &old,
                &new,
            );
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
        .flat_map(|sequence| sequence.owners_mut())
    {
        rename_qualified_relation(schema, owner, &old, &new);
    }
    for child_key in linked_children {
        state.sync_relation_namespace(&child_key);
    }
}

fn rename_qualified_relation(
    schema: &mut String,
    name: &mut String,
    old: &RelationKey,
    new: &RelationKey,
) {
    if *schema == old.0 && *name == old.1 {
        schema.clone_from(&new.0);
        name.clone_from(&new.1);
    }
}

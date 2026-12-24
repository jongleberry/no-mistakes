use super::{expressions, RelationKey, SchemaState};

pub(in crate::schema_state::replay::alter) fn rename(
    state: &mut SchemaState,
    targets: &[RelationKey],
    old: &str,
    new: &str,
    at: &crate::schema_state::SchemaProvenance,
) {
    crate::schema_state::replay::auxiliary::rename_column_dependency(state, targets, old, new, at);
    let new = new.to_string();
    for candidates in state.competing_sequence_indexes.values_mut() {
        for target in targets {
            for columns in candidates.get_mut(target).into_iter().flatten() {
                rename_key_columns(columns, old, &new);
            }
        }
    }
    for key in targets {
        let relation = state
            .relations
            .get_mut(key)
            .expect("existing mutation target");
        if let Some(view) = &mut relation.view {
            crate::schema_state::replay::auxiliary::rename_output(
                view,
                &relation.columns,
                old,
                &new,
            );
        }
        crate::schema_state::replay::auxiliary::rename_local_column(relation, old, &new, at);
        if let Some(expression) = &mut relation.partition_key_ast {
            expressions::rename(expression, old, &new);
            relation.partition_key = Some(expression.to_string());
        }
        for column in &mut relation.columns {
            if column.name == old {
                column.name.clone_from(&new);
                column.last_binding_change = Some(Box::new(at.clone()));
            }
            if let Some(expression) = &mut column.generated_ast {
                expressions::rename(expression, old, &new);
                column.generated_expression = Some(expression.to_string());
            }
        }
        if let Some(pk) = &mut relation.primary_key {
            rename_key_columns(&mut pk.columns, old, &new);
        }
        for unique in relation.unique_constraints.values_mut() {
            rename_key_columns(&mut unique.columns, old, &new);
        }
        for fk in relation.foreign_keys.values_mut() {
            rename_key_columns(&mut fk.columns, old, &new);
        }
        // A dropped index still tells which column it was for.
        let removed = relation.removed_indexes.iter_mut().map(|(index, _)| index);
        for index in relation.indexes.values_mut().chain(removed) {
            expressions::rename_index_column(index, key, old, &new);
        }
        for check in relation.check_constraints.values_mut() {
            if let Some(expression) = &mut check.expression {
                expressions::rename(expression, old, &new);
                check.definition = crate::schema_state::replay::apply_constraints::check_definition(
                    expression,
                    check.no_inherit,
                );
            }
        }
    }
    for relation in state.relations.values_mut() {
        for fk in relation.foreign_keys.values_mut() {
            if targets.contains(&(fk.referenced_schema.clone(), fk.referenced_table.clone())) {
                rename_key_columns(&mut fk.referenced_columns, old, &new);
            }
        }
    }
    for sequence in state.sequences.values_mut() {
        for (schema, table, column) in sequence.owners_mut() {
            if column == old && targets.contains(&(schema.clone(), table.clone())) {
                column.clone_from(&new);
            }
        }
    }
}

pub(in crate::schema_state::replay::alter) fn rename_key_columns(
    columns: &mut [String],
    old: &str,
    new: &String,
) {
    for column in columns {
        if column == old {
            column.clone_from(new);
        }
    }
}

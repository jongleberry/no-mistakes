use super::super::{alter, apply_table};
use crate::schema_state::{SchemaColumn, SchemaProvenance, SchemaState, SqlQualifiedName};

pub(super) fn drop(
    state: &mut SchemaState,
    matches_type: impl Fn(&SchemaColumn) -> bool,
    at: &SchemaProvenance,
) {
    let mut roots = Vec::new();
    let mut columns = Vec::new();
    for (key, relation) in state
        .relations
        .iter()
        .filter(|(_, relation)| relation.view.is_none())
    {
        let matching = relation
            .columns
            .iter()
            .filter(|column| matches_type(column));
        if relation
            .partition_key_ast
            .as_ref()
            .is_some_and(|expression| {
                matching
                    .clone()
                    .any(|column| alter::expressions::references(expression, &column.name))
            })
        {
            roots.push(key.clone());
        } else {
            columns.extend(matching.map(|column| (key.clone(), column.name.clone())));
        }
    }
    for (schema, name) in roots {
        let table = SqlQualifiedName {
            schema: Some(schema),
            name,
        };
        if super::resolve::relation_key(state, &table).is_some() {
            apply_table::drop_table(state, &table, true, true, at);
        }
    }
    for (relation, column) in columns {
        if state.relations.contains_key(&relation) {
            alter::drop_column_cascade(state, &relation, &column, at);
        }
    }
}

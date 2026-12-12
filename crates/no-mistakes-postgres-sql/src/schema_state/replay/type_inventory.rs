use crate::schema_state::{
    SchemaState, SqlSchemaAuxiliaryEvent as Auxiliary, SqlSchemaEventKind as Kind,
};

pub(super) fn record_type_creation(state: &mut SchemaState, kind: &Kind) {
    if state.fresh_type_schemas.is_empty() {
        return;
    }
    if let Kind::AddColumn { table, column, .. } = kind {
        // Existing rows can evaluate a volatile default during ADD COLUMN.
        // A column already present on the target cannot be added again.
        if column
            .default_expression
            .as_deref()
            .is_some_and(crate::migration::opaque_default)
            && !table
                .schema
                .as_deref()
                .filter(|schema| super::guards::proven_occupied_name(state, schema, &table.name))
                .and_then(|schema| state.relation(schema, &table.name))
                .is_some_and(|rel| {
                    rel.coverage.columns.is_proven()
                        && rel
                            .columns
                            .iter()
                            .any(|existing| existing.name == column.name)
                })
        {
            state.fresh_type_schemas.clear();
        }
        return;
    }
    let (owner, created) = match kind {
        Kind::CreateTable(table) if !table.temporary => (&table.table.schema, &table.table.name),
        Kind::Auxiliary(event) => match event.as_ref() {
            Auxiliary::CreateView(view) if !view.temporary => (&view.name.schema, &view.name.name),
            Auxiliary::CreateDomain { name, .. } | Auxiliary::CreateEnum { name, .. } => {
                (&name.schema, &name.name)
            }
            // Even a view outside the selected files can bring a row type into scope.
            Auxiliary::SetViewSchema { schema, name, .. } => {
                if let Some(names) = state.fresh_type_schemas.get_mut(schema) {
                    names.insert(name.name.clone());
                }
                return;
            }
            Auxiliary::RenameView { name, new, .. } => (&name.schema, new),
            Auxiliary::CreateUnmodeledType { name } => {
                // A range can also introduce an independently named multirange.
                let path = &state.search_path;
                let explicit = state.search_path_explicit;
                state.fresh_type_schemas.retain(|schema, _| {
                    !possible_destination(path, explicit, name.schema.as_deref(), schema)
                });
                return;
            }
            _ => return,
        },
        _ => return,
    };
    for (schema, names) in &mut state.fresh_type_schemas {
        if possible_destination(
            &state.search_path,
            state.search_path_explicit,
            owner.as_deref(),
            schema,
        ) {
            names.insert(created.clone());
        }
    }
}

fn possible_destination(
    path: &[String],
    explicit: bool,
    owner: Option<&str>,
    schema: &str,
) -> bool {
    if let Some(owner) = owner {
        return owner == schema;
    }
    // The default path includes "$user". Its actual role schema is unknown,
    // and PostgreSQL can skip absent or inaccessible entries on explicit paths.
    !explicit || path.is_empty() || path.iter().any(|entry| entry == "$user" || entry == schema)
}

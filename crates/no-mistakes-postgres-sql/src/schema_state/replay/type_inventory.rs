use crate::schema_state::{
    SchemaState, SqlSchemaAuxiliaryEvent as Auxiliary, SqlSchemaEventKind as Kind,
};

pub(super) fn record_type_creation(state: &mut SchemaState, kind: &Kind) {
    if state.fresh_type_schemas.is_empty() {
        return;
    }
    let name = match kind {
        Kind::CreateTable(table) if !table.temporary => &table.table,
        Kind::Auxiliary(event) => match event.as_ref() {
            Auxiliary::CreateView(view) if !view.temporary => &view.name,
            Auxiliary::CreateDomain { name, .. } | Auxiliary::CreateEnum { name, .. } => name,
            Auxiliary::CreateUnmodeledType { name } => {
                // Range types can also introduce an independently named multirange.
                if let Some(schema) = &name.schema {
                    state.fresh_type_schemas.remove(schema);
                } else {
                    for schema in &state.search_path {
                        state.fresh_type_schemas.remove(schema);
                    }
                }
                return;
            }
            _ => return,
        },
        _ => return,
    };
    if let Some(schema) = &name.schema {
        if let Some(names) = state.fresh_type_schemas.get_mut(schema) {
            names.insert(name.name.clone());
        }
    } else {
        // PostgreSQL can skip absent or inaccessible schemas when choosing where to create a type.
        for schema in &state.search_path {
            if let Some(names) = state.fresh_type_schemas.get_mut(schema) {
                names.insert(name.name.clone());
            }
        }
    }
}

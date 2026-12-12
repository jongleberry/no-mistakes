use crate::schema_state::{
    SchemaState, SqlSchemaAuxiliaryEvent as Auxiliary, SqlSchemaConstraintDef,
    SqlSchemaEventKind as Kind,
};

pub(super) fn record_type_creation(state: &mut SchemaState, kind: &Kind) {
    if state.fresh_type_schemas.is_empty() {
        return;
    }
    let (owner, created) = match kind {
        Kind::CreateTable(table) if !table.temporary => (&table.table.schema, &table.table.name),
        Kind::Auxiliary(event) => match event.as_ref() {
            Auxiliary::CreateView(view) if !view.temporary => {
                if view.materialized
                    && !view.functions.is_empty()
                    && !view.name.schema.as_deref().is_some_and(|schema| {
                        super::guards::proven_occupied_name(state, schema, &view.name.name)
                    })
                {
                    state.fresh_type_schemas.clear();
                    return;
                }
                (&view.name.schema, &view.name.name)
            }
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

pub(super) fn alter_may_create_type(state: &SchemaState, kind: &Kind) -> bool {
    if state.fresh_type_schemas.is_empty() {
        return false;
    }
    let (table, column, constraints) = match kind {
        Kind::AddConstraint { constraint, .. } => return executes_check(constraint),
        Kind::AddColumn {
            table,
            column,
            constraints,
            ..
        } => (table, column, constraints),
        _ => return false,
    };
    // A column already present on the target cannot be added again.
    (column
        .default_expression
        .as_deref()
        .is_some_and(calls_routine)
        || constraints.iter().any(executes_check))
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
}

fn executes_check(constraint: &SqlSchemaConstraintDef) -> bool {
    matches!(constraint, SqlSchemaConstraintDef::Check { expression, validated: true, .. }
        if calls_routine(expression))
}

fn calls_routine(expr: &sqlparser::ast::Expr) -> bool {
    use std::ops::ControlFlow;
    // A built-in spelling alone cannot exclude user-defined overloads.
    crate::erased_visit_fn::visit_expressions(expr, |node| match node {
        sqlparser::ast::Expr::Function(_) => ControlFlow::Break(()),
        _ => ControlFlow::Continue(()),
    })
    .is_break()
}

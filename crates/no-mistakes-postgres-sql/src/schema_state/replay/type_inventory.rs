use crate::schema_state::{
    SchemaState, SqlSchemaAuxiliaryEvent as Auxiliary, SqlSchemaConstraintDef,
    SqlSchemaEventKind as Kind,
};

impl SchemaState {
    pub(super) fn record_created_schema(&mut self, name: &str) {
        self.fresh_type_schemas
            .insert(name.to_owned(), Default::default());
        if let Some(order) = self.last_routine_inventory_drop {
            // The earlier namespace may still have replayed definitions after DROP OWNED.
            self.clear_routines_in_schema(name);
            self.routine_schema_start.insert(name.to_owned(), order);
        }
    }
}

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
        && !column_present(state, table, &column.name)
}

fn column_present(
    state: &SchemaState,
    table: &crate::schema_state::SqlQualifiedName,
    name: &str,
) -> bool {
    table
        .schema
        .as_deref()
        .filter(|schema| super::guards::proven_occupied_name(state, schema, &table.name))
        .and_then(|schema| state.relation(schema, &table.name))
        .is_some_and(|rel| {
            rel.coverage.columns.is_proven()
                && rel.columns.iter().any(|existing| existing.name == name)
        })
}

fn executes_check(constraint: &SqlSchemaConstraintDef) -> bool {
    matches!(constraint, SqlSchemaConstraintDef::Check { expression, validated: true, .. }
        if calls_routine(expression))
}

pub(super) fn calls_routine(expr: &sqlparser::ast::Expr) -> bool {
    use std::ops::ControlFlow;
    // A built-in spelling alone cannot exclude user-defined overloads.
    crate::erased_visit_fn::visit_expressions(expr, |node| match node {
        sqlparser::ast::Expr::Function(_) => ControlFlow::Break(()),
        _ if crate::routine_syntax::overloadable_builtin_form(node) => ControlFlow::Break(()),
        _ => ControlFlow::Continue(()),
    })
    .is_break()
}

// PostgreSQL can evaluate a nonvolatile default in the ADD COLUMN pass,
// before binding any CHECK in the same ALTER, regardless of textual order.
pub(super) fn prepare_defaults(state: &mut SchemaState, steps: &[super::Step<'_>]) {
    if state.fresh_type_schemas.is_empty() {
        return;
    }
    let order = steps[0].sort_key().0;
    for step in steps.iter().take_while(|step| step.sort_key().0 == order) {
        let super::Step::Event(event) = step else {
            continue;
        };
        let Kind::AddColumn { table, column, .. } = &event.kind else {
            continue;
        };
        if let Some(expr) = column.default_expression.as_deref() {
            if calls_routine(expr)
                && !rewrite_only(state, expr)
                && !column_present(state, table, &column.name)
            {
                state.fresh_type_schemas.clear();
                return;
            }
        }
    }
}

fn rewrite_only(state: &SchemaState, expr: &sqlparser::ast::Expr) -> bool {
    use sqlparser::ast::{Expr, FunctionArguments};
    let Expr::Function(call) = expr else {
        return false;
    };
    // A qualified zero-argument call has an exact signature. Unknown
    // overloads and arguments with implicit casts remain conservative.
    if !matches!(&call.args, FunctionArguments::List(list) if list.args.is_empty()) {
        return false;
    }
    let Some(name) = crate::schema_state::extract::qualified_name(&call.name) else {
        return false;
    };
    let Some(schema) = name.schema else {
        return false;
    };
    let key = crate::schema_state::SchemaFunctionKey {
        schema,
        name: name.name,
        argument_types: Vec::new(),
    };
    state
        .functions
        .get(&key)
        .is_some_and(|f| f.volatile && f.has_proven_definition())
}

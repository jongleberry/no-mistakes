use crate::erased_visit_mut::VisitMutErased;
use crate::schema_state::{call_arguments::count_star, SchemaState, SqlSchemaFunctionRef};
use sqlparser::ast::{Expr, Query, VisitorMut};
use std::{borrow::Cow, ops::ControlFlow};

fn catalog_is_first(state: &SchemaState) -> bool {
    // PostgreSQL searches its catalog implicitly first unless it appears in
    // search_path, and never searches the temporary schema for routines.
    state
        .search_path
        .iter()
        .position(|schema| schema == "pg_catalog")
        .is_none_or(|position| {
            state.search_path[..position]
                .iter()
                .all(|schema| schema == "pg_temp")
        })
}

fn is_unqualified_count(call: &SqlSchemaFunctionRef) -> bool {
    call.name.schema.is_none()
        && call.name.name == "count"
        && call.argument_types.as_deref() == Some(&[])
}

pub(super) fn bind<'a>(
    state: &SchemaState,
    query: &mut Option<Cow<'_, Query>>,
    calls: &'a [SqlSchemaFunctionRef],
) -> impl Iterator<Item = &'a SqlSchemaFunctionRef> + Clone {
    let catalog_count = catalog_is_first(state);
    if catalog_count && calls.iter().any(is_unqualified_count) {
        if let Some(query) = query {
            qualify(query);
        }
    }
    calls
        .iter()
        .filter(move |call| !(catalog_count && is_unqualified_count(call)))
}

fn qualify(query: &mut Cow<'_, Query>) {
    struct QualifyCount;

    impl VisitorMut for QualifyCount {
        type Break = ();

        fn pre_visit_expr(&mut self, expression: &mut Expr) -> ControlFlow<()> {
            if let Expr::Function(call) = expression {
                if count_star(call) == Some(None) {
                    call.name = super::super::relations::object_name("pg_catalog", "count");
                }
            }
            ControlFlow::Continue(())
        }
    }

    let _: ControlFlow<()> = query.to_mut().visit_mut_erased(&mut QualifyCount);
}

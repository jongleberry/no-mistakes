use super::{SchemaCoverageCategory, SqlQualifiedName, SqlSchemaEventKind};
use crate::idents::ident_key;
use crate::schema_state::OpaqueTablePresence;
pub(super) fn check_naming_column(expression: &sqlparser::ast::Expr) -> Option<String> {
    use crate::erased_visit_fn::visit_expressions;
    use sqlparser::ast::Expr;
    use std::ops::ControlFlow;

    let mut column = None;
    let flow = visit_expressions(expression, |node| {
        let ident = match node {
            Expr::Identifier(ident) => Some(ident),
            Expr::CompoundIdentifier(parts) => parts.last(),
            _ => None,
        };
        if let Some(ident) = ident {
            let name = ident_key(ident);
            if column.as_ref().is_some_and(|prior| prior != &name) {
                return ControlFlow::Break(());
            }
            column = Some(name);
        }
        ControlFlow::Continue(())
    });
    match flow {
        ControlFlow::Continue(()) => column,
        ControlFlow::Break(()) => None,
    }
}

pub(super) fn opaque_alter(
    table: &SqlQualifiedName,
    categories: Vec<SchemaCoverageCategory>,
    reason: &str,
) -> SqlSchemaEventKind {
    SqlSchemaEventKind::Opaque {
        target: Some(table.clone()),
        categories,
        reason: reason.to_string(),
        table_presence: OpaqueTablePresence::None,
        opaque_query: false,
    }
}

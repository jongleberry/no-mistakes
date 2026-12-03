use crate::erased_visit_fn::visit_expressions;
use crate::idents::ident_key;
use crate::schema_state::{SchemaState, SqlQualifiedName};
use sqlparser::ast::{ArrayElemTypeDef, DataType, Expr, Query};
use std::collections::BTreeSet;
use std::ops::ControlFlow;

pub(super) fn bound_types(state: &SchemaState, query: &Query) -> BTreeSet<(String, String)> {
    let mut types = BTreeSet::new();
    let _: ControlFlow<()> = visit_expressions(query, |expression| {
        if let Some(name) = cast_type(expression) {
            types.extend(super::named::enum_key(state, &name));
        }
        ControlFlow::Continue(())
    });
    types
}

pub(super) fn cast_type(expression: &Expr) -> Option<SqlQualifiedName> {
    let mut data_type = match expression {
        Expr::Cast { data_type, .. } => data_type,
        Expr::TypedString(typed) => &typed.data_type,
        _ => return None,
    };
    while let DataType::Array(
        ArrayElemTypeDef::SquareBracket(element, _) | ArrayElemTypeDef::Qualified(element, _),
    ) = data_type
    {
        data_type = element;
    }
    let DataType::Custom(name, _) = data_type else {
        return None;
    };
    let mut parts = name
        .0
        .iter()
        .rev()
        .map(|part| part.as_ident().map(ident_key));
    Some(SqlQualifiedName {
        name: parts.next()??,
        schema: parts.next().flatten(),
    })
}

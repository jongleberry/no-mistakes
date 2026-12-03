use crate::erased_visit_fn::visit_expressions;
use crate::idents::ident_key;
use crate::schema_state::{SchemaProvenance, SchemaState, SqlQualifiedName};
use sqlparser::ast::{ArrayElemTypeDef, DataType, Expr, Query};
use std::collections::BTreeSet;
use std::ops::ControlFlow;

#[derive(Default)]
pub(super) struct ViewTypeBindings {
    pub(super) enums: BTreeSet<(String, String)>,
    pub(super) candidates: BTreeSet<SqlQualifiedName>,
    pub(super) unresolved_array: bool,
}

pub(super) fn bound_types(state: &SchemaState, query: &Query) -> ViewTypeBindings {
    let mut bindings = ViewTypeBindings::default();
    let _: ControlFlow<()> = visit_expressions(query, |expression| {
        if let Some(name) = cast_type(expression) {
            if super::named::catalog_type_is_first(state, &name) {
                return ControlFlow::Continue(());
            }
            if let Some(key) = super::named::enum_key(state, &name) {
                bindings.enums.insert(key);
            } else {
                if let Some(array_element) = name.name.strip_prefix('_') {
                    let element = SqlQualifiedName {
                        schema: name.schema.clone(),
                        name: array_element.to_string(),
                    };
                    if super::named::enum_key(state, &element).is_some() {
                        bindings.unresolved_array = true;
                        bindings.candidates.insert(element);
                    }
                }
                bindings.candidates.insert(name);
            }
        }
        ControlFlow::Continue(())
    });
    bindings
}

pub(super) fn invalidate_view_candidates(
    state: &mut SchemaState,
    dropped: &SqlQualifiedName,
    at: &SchemaProvenance,
) {
    let targets = state
        .relations
        .iter()
        .filter_map(|(key, relation)| {
            let view = relation.view.as_ref()?;
            view.type_candidates
                .iter()
                .any(|candidate| {
                    candidate.name == dropped.name
                        && candidate.schema.as_ref().is_none_or(|schema| {
                            dropped.schema.as_ref().is_none_or(|owner| owner == schema)
                        })
                })
                .then(|| key.clone())
        })
        .collect();
    super::views::invalidate_targets(state, targets, true, at);
}

pub(super) fn query_uses_search_path(query: &Query) -> bool {
    visit_expressions(query, |expression| {
        if cast_type(expression).is_some_and(|name| name.schema.is_none()) {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    })
    .is_break()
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

pub(super) fn relation_type(data_type: &str) -> Option<SqlQualifiedName> {
    let parts = crate::decoded_parts(data_type.strip_suffix("[]").unwrap_or(data_type));
    match parts.as_slice() {
        [name] if super::type_uses_search_path(data_type) => Some(SqlQualifiedName {
            schema: None,
            name: name.clone(),
        }),
        [schema, name] => Some(SqlQualifiedName {
            schema: Some(schema.clone()),
            name: name.clone(),
        }),
        _ => None,
    }
}

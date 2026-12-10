use crate::erased_visit_fn::visit_expressions;
use crate::idents::ident_key;
use crate::schema_state::type_identity::{generated_array_may_precede, qualified_type_identity};
use crate::schema_state::{SchemaProvenance, SchemaState, SqlQualifiedName};
use sqlparser::ast::{ArrayElemTypeDef, DataType, Expr, Query};
use std::collections::BTreeSet;
use std::ops::ControlFlow;

mod domain_removals;
pub(super) use domain_removals::invalidate_domain_view_removals;

#[derive(Default)]
pub(super) struct ViewTypeBindings {
    pub(super) named_types: BTreeSet<(String, String)>,
    pub(super) row_types: BTreeSet<(String, String)>,
    pub(super) unqualified_row_type: bool,
    pub(super) candidates: BTreeSet<SqlQualifiedName>,
    pub(super) unresolved_array: bool,
}

pub(super) fn bound_types(state: &SchemaState, query: &Query) -> ViewTypeBindings {
    let mut bindings = ViewTypeBindings::default();
    let _: ControlFlow<()> =
        visit_expressions(query, |expression| {
            if let Some(name) = cast_type(expression) {
                let domain = qualified_type_identity(
                    state,
                    name.schema.as_deref(),
                    &name.name,
                    &state.search_path,
                )
                .filter(|key| state.domains.contains_key(key));
                if let Some(key) = domain {
                    if name.schema.is_none()
                        && (state.uncertain_domains.contains(&key)
                            || generated_array_may_precede(state, &name, &key.0))
                    {
                        let alternatives = super::domains::possible_bases(state, &name, true);
                        bindings.candidates.extend(alternatives.into_iter().map(
                            |(schema, name)| SqlQualifiedName {
                                schema: Some(schema),
                                name,
                            },
                        ));
                    } else {
                        bindings.named_types.insert(key);
                    }
                } else if let Some(key) = row_type_key(state, &name) {
                    bindings.row_types.insert(key);
                    bindings.unqualified_row_type |= name.schema.is_none();
                } else if super::named::catalog_type_is_first(state, &name) {
                    return ControlFlow::Continue(());
                } else if let Some(key) = super::named::enum_key(state, &name) {
                    bindings.named_types.insert(key);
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

fn row_type_key(state: &SchemaState, name: &SqlQualifiedName) -> Option<(String, String)> {
    if let Some(schema) = &name.schema {
        let key = (schema.clone(), name.name.clone());
        return state.relations.contains_key(&key).then_some(key);
    }
    for schema in super::super::resolve::effective_search_path(state) {
        let qualified = SqlQualifiedName {
            schema: Some(schema.clone()),
            name: name.name.clone(),
        };
        if super::named::catalog_type_is_first(state, &qualified) {
            return None;
        }
        let key = (schema, name.name.clone());
        if state.enums.contains_key(&key) {
            return None;
        }
        if state.relations.contains_key(&key) {
            return Some(key);
        }
    }
    None
}

pub(in crate::schema_state::replay) fn invalidate_view_candidates(
    state: &mut SchemaState,
    dropped: &SqlQualifiedName,
    at: &SchemaProvenance,
) {
    invalidate_matching_view_candidates(state, at, |candidate| {
        candidate.name == dropped.name
            && candidate
                .schema
                .as_ref()
                .is_none_or(|schema| dropped.schema.as_ref().is_none_or(|owner| owner == schema))
    });
}

pub(super) fn invalidate_matching_view_candidates(
    state: &mut SchemaState,
    at: &SchemaProvenance,
    matches: impl Fn(&SqlQualifiedName) -> bool,
) {
    let targets = state
        .relations
        .iter()
        .filter_map(|(key, relation)| {
            let view = relation.view.as_ref()?;
            view.type_candidates
                .iter()
                .any(&matches)
                .then(|| key.clone())
        })
        .collect();
    super::views::invalidate_targets(state, targets, at);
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

pub(super) fn cast_data_type(expression: &Expr) -> Option<&DataType> {
    match expression {
        Expr::Cast { data_type, .. } => Some(data_type),
        Expr::TypedString(typed) => Some(&typed.data_type),
        _ => None,
    }
}

pub(super) fn enum_view_dependents(
    state: &SchemaState,
    matches: impl Fn(&(String, String)) -> bool,
) -> Vec<(String, String)> {
    state
        .relations
        .iter()
        .filter(|(_, relation)| {
            relation.view.as_ref().is_some_and(|view| {
                view.type_dependencies.iter().any(&matches)
                    || (relation.coverage.columns.is_proven()
                        && relation
                            .columns
                            .iter()
                            .any(|column| column.enum_type.as_ref().is_some_and(&matches)))
            })
        })
        .map(|(key, _)| key.clone())
        .collect()
}

pub(super) fn cast_type(expression: &Expr) -> Option<SqlQualifiedName> {
    let mut data_type = cast_data_type(expression)?;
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

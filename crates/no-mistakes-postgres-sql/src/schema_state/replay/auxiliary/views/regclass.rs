use super::{resolve, RelationKey, SchemaState};
use crate::erased_visit_fn::visit_expressions;
use crate::idents::{ident_key, unwrap_expr};
use crate::schema_state::regclass::{literal_reference, reference, Reference};
use sqlparser::ast::{Expr, Query};
use std::collections::BTreeSet;
use std::ops::ControlFlow;

pub(in crate::schema_state::replay::auxiliary) fn uses_search_path(query: &Query) -> bool {
    visit_expressions(query, |node| match view_reference(node) {
        Some(Reference::Name(name)) if name.schema.is_none() => ControlFlow::Break(()),
        _ => ControlFlow::Continue(()),
    })
    .is_break()
}

#[derive(Default)]
pub(super) struct Bindings {
    pub(super) bound: BTreeSet<RelationKey>,
    pub(super) unresolved: bool,
    pub(super) unqualified: bool,
}

pub(super) fn bind(state: &SchemaState, query: &Query) -> Bindings {
    let mut bindings = Bindings::default();
    let _: ControlFlow<()> = visit_expressions(query, |node| {
        match view_reference(node) {
            Some(Reference::Name(name)) => {
                if let Some(key) = resolve::relation_key(state, &name) {
                    bindings.bound.insert(key);
                    bindings.unqualified |= name.schema.is_none();
                } else {
                    bindings.unresolved = true;
                }
            }
            Some(Reference::UnresolvedLiteral) => bindings.unresolved = true,
            None => (),
        }
        ControlFlow::Continue(())
    });
    bindings
}

fn view_reference(expression: &Expr) -> Option<Reference> {
    use crate::schema_state::replay::dependencies::expressions::relation_argument;
    if let Some(reference) = reference(expression) {
        return Some(reference);
    }
    let Expr::Function(function) = expression else {
        return None;
    };
    let [schema, _] = function.name.0.as_slice() else {
        return None;
    };
    if ident_key(schema.as_ident()?) != "pg_catalog" {
        return None;
    }
    let Expr::Value(value) = unwrap_expr(relation_argument(function)?) else {
        return None;
    };
    literal_reference(value)
}

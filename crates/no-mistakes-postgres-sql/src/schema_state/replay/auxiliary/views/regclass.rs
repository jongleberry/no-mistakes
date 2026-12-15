use super::{resolve, RelationKey, SchemaState};
use crate::erased_visit_fn::{visit_expressions, visit_table_factors};
use crate::idents::{ident_key, unwrap_expr};
use crate::schema_state::regclass::{literal_reference, reference, Reference};
use sqlparser::ast::{Expr, FunctionArg, ObjectName, Query, TableFactor};
use std::collections::BTreeSet;
use std::ops::ControlFlow;

pub(in crate::schema_state::replay::auxiliary) fn uses_search_path(query: &Query) -> bool {
    let uses_unqualified = |found: Option<Reference>| match found {
        Some(Reference::Name(name)) if name.schema.is_none() => ControlFlow::Break(()),
        _ => ControlFlow::Continue(()),
    };
    visit_expressions(query, |node| uses_unqualified(view_reference(node))).is_break()
        || visit_table_factors(query, |factor| {
            uses_unqualified(table_factor_reference(factor))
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
    let mut record = |found: Option<Reference>| {
        match found {
            Some(Reference::Name(name)) => {
                if let Some(key) = resolve::regclass_relation_key(state, &name) {
                    bindings.bound.insert(key);
                    bindings.unqualified |= name.schema.is_none();
                } else {
                    bindings.unresolved = true;
                }
            }
            Some(Reference::UnresolvedLiteral) => bindings.unresolved = true,
            None => (),
        }
        ControlFlow::Continue::<()>(())
    };
    let _ = visit_expressions(query, |node| record(view_reference(node)));
    let _ = visit_table_factors(query, |factor| record(table_factor_reference(factor)));
    bindings
}

fn view_reference(expression: &Expr) -> Option<Reference> {
    if let Some(reference) = reference(expression) {
        return Some(reference);
    }
    let Expr::Function(function) = expression else {
        return None;
    };
    let sqlparser::ast::FunctionArguments::List(args) = &function.args else {
        return None;
    };
    args.clauses
        .is_empty()
        .then(|| call_reference(&function.name, &args.args))
        .flatten()
}

fn table_factor_reference(factor: &TableFactor) -> Option<Reference> {
    match factor {
        TableFactor::Table {
            name,
            args: Some(table_args),
            ..
        } => call_reference(name, &table_args.args),
        TableFactor::Function { name, args, .. } => call_reference(name, args),
        _ => None,
    }
}

fn call_reference(name: &ObjectName, args: &[FunctionArg]) -> Option<Reference> {
    use crate::schema_state::replay::dependencies::expressions::relation_name_argument;
    let [schema, _] = name.0.as_slice() else {
        return None;
    };
    if ident_key(schema.as_ident()?) != "pg_catalog" {
        return None;
    }
    let Expr::Value(value) = unwrap_expr(relation_name_argument(name, args)?) else {
        return None;
    };
    literal_reference(value)
}

pub(super) fn view_kind(materialized: bool) -> crate::schema_state::SchemaRelationKind {
    if materialized {
        crate::schema_state::SchemaRelationKind::MaterializedView
    } else {
        crate::schema_state::SchemaRelationKind::View
    }
}

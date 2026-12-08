use crate::erased_visit::VisitErased;
use crate::erased_visit_mut::VisitMutErased;
use crate::idents::ident_key;
use crate::schema_state::{SchemaIndex, SchemaRelation};
use sqlparser::ast::{Expr, Value, Visitor, VisitorMut};
use std::collections::BTreeSet;
use std::ops::ControlFlow;

pub(super) enum Candidate {
    Reusable(String),
    Unknown,
    Absent,
}

pub(super) fn attachment_candidate(
    relation: &SchemaRelation,
    parent: &SchemaIndex,
    link: &(String, String, String),
    excluded: Option<&BTreeSet<String>>,
) -> Candidate {
    let candidate = relation
        .indexes
        .values()
        .filter_map(|index| {
            if index.partition_of.as_ref() == Some(link) {
                return Some((index, true));
            }
            (index.partition_of.is_none()
                && excluded.is_none_or(|names| !names.contains(&index.name))
                && compatible_index_shape(index, parent))
            .then(|| (index, same_expressions(index, parent)))
        })
        .min_by_key(|(index, _)| (index.partition_of.is_none(), index.creation_order));
    match candidate {
        Some((index, _)) if index.partition_of.is_some() => Candidate::Reusable(index.name.clone()),
        Some((_, false)) => Candidate::Unknown,
        Some((index, true))
            if parent
                .keys
                .iter()
                .chain(&index.keys)
                .any(|key| key.opclass.is_some() || key.collation.is_some()) =>
        {
            Candidate::Unknown
        }
        _ if !relation.coverage.indexes.is_proven() => Candidate::Unknown,
        Some((index, true)) => Candidate::Reusable(index.name.clone()),
        None => Candidate::Absent,
    }
}

fn compatible_index_shape(child: &SchemaIndex, parent: &SchemaIndex) -> bool {
    child.unique == parent.unique
        && (!parent.constraint_backed
            || (child.constraint_backed && child.primary == parent.primary))
        && child.access_method == parent.access_method
        && child.include_columns == parent.include_columns
        && child.predicate.is_some() == parent.predicate.is_some()
        && nulls_distinct(child) == nulls_distinct(parent)
        && child.keys.len() == parent.keys.len()
        && child
            .keys
            .iter()
            .zip(&parent.keys)
            .all(|(left, right)| left.column == right.column)
}

fn same_expressions(child: &SchemaIndex, parent: &SchemaIndex) -> bool {
    !has_unproven_routine_bindings(child)
        && !has_unproven_routine_bindings(parent)
        && same_predicate(child, parent)
        && child
            .keys
            .iter()
            .zip(&parent.keys)
            .enumerate()
            .all(|(position, (left, right))| {
                left.column.is_some()
                    || left.expression == right.expression
                    || same_normalized_expression(
                        expression_key(child, position),
                        expression_key(parent, position),
                    )
            })
}

fn has_unproven_routine_bindings(index: &SchemaIndex) -> bool {
    struct RoutineBinding;
    impl Visitor for RoutineBinding {
        type Break = ();

        fn pre_visit_expr(&mut self, expr: &Expr) -> ControlFlow<Self::Break> {
            if let Expr::Function(function) = expr {
                if !matches!(
                    function.name.0.as_slice(),
                    [schema, _] if schema.as_ident().is_some_and(|schema| ident_key(schema) == "pg_catalog")
                ) {
                    return ControlFlow::Break(());
                }
            }
            ControlFlow::Continue(())
        }
    }
    index
        .ast
        .as_ref()
        .is_some_and(|ast| ast.visit_erased(&mut RoutineBinding).is_break())
}

fn expression_key(index: &SchemaIndex, position: usize) -> Option<&Expr> {
    Some(&index.ast.as_ref()?.columns.get(position)?.column.expr)
}

fn nulls_distinct(index: &SchemaIndex) -> bool {
    index
        .ast
        .as_ref()
        .and_then(|ast| ast.nulls_distinct)
        .unwrap_or(true)
}

fn same_predicate(left: &SchemaIndex, right: &SchemaIndex) -> bool {
    if left.predicate == right.predicate {
        return true;
    }
    same_normalized_expression(
        left.ast.as_ref().and_then(|ast| ast.predicate.as_ref()),
        right.ast.as_ref().and_then(|ast| ast.predicate.as_ref()),
    )
}

fn same_normalized_expression(left: Option<&Expr>, right: Option<&Expr>) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => without_parentheses(left) == without_parentheses(right),
        _ => false,
    }
}

fn without_parentheses(predicate: &Expr) -> Expr {
    struct Strip;
    impl VisitorMut for Strip {
        type Break = ();

        fn pre_visit_expr(&mut self, expr: &mut Expr) -> ControlFlow<Self::Break> {
            while let Expr::Nested(inner) = expr {
                *expr = std::mem::replace(inner.as_mut(), Expr::Value(Value::Null.into()));
            }
            ControlFlow::Continue(())
        }
    }
    let mut result = predicate.clone();
    let _ = result.visit_mut_erased(&mut Strip);
    result
}

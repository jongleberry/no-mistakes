use super::super::super::row_variant::is_row_variant;
use super::{bare, occurrence, BaseRel, Expr, InTarget, PlaceholderPositions};
use crate::erased_visit_fn::visit_expressions;
use crate::idents::object_name_identity;
use sqlparser::ast::{FunctionArguments, ObjectName};
use std::ops::ControlFlow;

pub(super) struct Bound {
    pub(super) independent: bool,
    // Whole-row reads disqualify sibling lookups without changing same-side anchors.
    pub(super) reads_whole_row: bool,
}

fn reads_row(expr: &Expr, rels: &[BaseRel], target: Option<&str>) -> bool {
    let matches = |name: &ObjectName| {
        let qualifier = object_name_identity(name);
        rels.iter().any(|rel| {
            Some(super::key(rel)) == target
                && super::super::scope::matches_qualifier(rel, &qualifier)
        })
    };
    match expr {
        Expr::QualifiedWildcard(name, _) => matches(name),
        Expr::Function(function) => [&function.args, &function.parameters].into_iter().any(|args| {
            matches!(args, FunctionArguments::List(list) if crate::usage::qualified_stars(&list.args).any(matches))
        }),
        _ => false,
    }
}

pub(super) fn inspect(
    expr: &Expr,
    target: Option<&str>,
    rels: &[BaseRel],
    positions: PlaceholderPositions<'_>,
) -> Bound {
    let mut reads_whole_row = false;
    let independent = visit_expressions(expr, |child| {
        reads_whole_row |= reads_row(child, rels, target);
        let unsafe_value = match child {
            Expr::Subquery(_)
            | Expr::Exists { .. }
            | Expr::In {
                target: InTarget::Subquery(_),
                ..
            }
            | Expr::Collate { .. } => true,
            Expr::Function(function) if is_row_variant(&function.name) => true,
            Expr::Identifier(_) | Expr::CompoundIdentifier(_)
                if bare(child, positions).is_some() =>
            {
                occurrence(rels, child).is_none_or(|source| Some(source) == target)
            }
            _ => false,
        };
        if unsafe_value {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    })
    .is_continue();
    Bound {
        independent,
        reads_whole_row,
    }
}

use super::super::super::{keys, BOUNDED_VIEW_MARKER};
use super::super::occurrences::Occurrences;
use crate::statements::SqlRelationPredicateFact;
use crate::SchemaCatalog;
use no_mistakes_postgres_sql::bound_expr::conjuncts_of;
use no_mistakes_postgres_sql::idents::{ident_key, unwrap_expr};
use sqlparser::ast::{
    Distinct, Expr, GroupByExpr, InTarget, JoinConstraint, JoinOperator, Query, Select, SelectItem,
    SetExpr, TableFactor,
};
use std::collections::BTreeSet;
use std::ops::ControlFlow;

pub(in crate::view_bounds::joins) fn mark_conjunct_in_semi_joins(
    select: &Select,
    child_outer: &BTreeSet<String>,
    relations: &mut [&mut SqlRelationPredicateFact],
    occurrences: &Occurrences,
    catalog: &SchemaCatalog,
) {
    let mut conjuncts = Vec::new();
    if let Some(selection) = &select.selection {
        conjuncts_of(selection, &mut conjuncts);
    }
    for from in &select.from {
        for join in &from.joins {
            if let JoinOperator::Join(JoinConstraint::On(on))
            | JoinOperator::Inner(JoinConstraint::On(on)) = &join.join_operator
            {
                conjuncts_of(on, &mut conjuncts);
            }
        }
    }
    for conjunct in conjuncts {
        if let Expr::In {
            expr: lhs,
            target: InTarget::Subquery(subquery),
            negated: false,
            ..
        } = unwrap_expr(&conjunct)
        {
            if expr_uses_only_outer_bounded(lhs, child_outer) {
                mark_in_subquery_unique_key(subquery, relations, occurrences, catalog);
            }
        }
    }
}

fn expr_uses_only_outer_bounded(expr: &Expr, outer_bounded: &BTreeSet<String>) -> bool {
    let (mut saw_bounded, mut ok) = (false, true);
    let _ =
        no_mistakes_postgres_sql::erased_visit_fn::visit_expressions(expr, |child| match child {
            Expr::CompoundIdentifier(parts) => match parts.as_slice() {
                [q, _] if outer_bounded.contains(&ident_key(q)) => {
                    saw_bounded = true;
                    ControlFlow::Continue(())
                }
                _ => {
                    ok = false;
                    ControlFlow::Break(())
                }
            },
            Expr::Identifier(_) | Expr::Subquery(_) | Expr::Exists { .. } => {
                ok = false;
                ControlFlow::Break(())
            }
            _ => ControlFlow::Continue(()),
        });
    ok && saw_bounded
}

fn mark_in_subquery_unique_key(
    subquery: &Query,
    relations: &mut [&mut SqlRelationPredicateFact],
    occurrences: &Occurrences,
    catalog: &SchemaCatalog,
) {
    if subquery.with.is_some() || subquery.limit_clause.is_some() || subquery.fetch.is_some() {
        return;
    }
    let SetExpr::Select(select) = &*subquery.body else {
        return;
    };
    if matches!(select.distinct, Some(Distinct::On(_)))
        || select.having.is_some()
        || select.qualify.is_some()
        || !select.named_window.is_empty()
        || !matches!(
            &select.group_by,
            GroupByExpr::Expressions(items, modifiers) if items.is_empty() && modifiers.is_empty()
        )
        || select.from.len() != 1
        || !select.from[0].joins.is_empty()
        || select.projection.len() != 1
    {
        return;
    }
    let TableFactor::Table {
        name,
        alias,
        args: None,
        ..
    } = &select.from[0].relation
    else {
        return;
    };
    let table_identity = no_mistakes_postgres_sql::idents::object_name_identity(name);
    let Some(table) = catalog.bounded_relation(&table_identity) else {
        return;
    };
    let expected_qualifier = alias.as_ref().map_or_else(
        || no_mistakes_postgres_sql::idents::relation_suffix_name(&table_identity).to_owned(),
        |a| ident_key(&a.name),
    );
    let col = match &select.projection[0] {
        SelectItem::UnnamedExpr(Expr::Identifier(id)) => ident_key(id),
        SelectItem::UnnamedExpr(Expr::CompoundIdentifier(parts))
            if parts.len() == 2 && ident_key(&parts[0]) == expected_qualifier =>
        {
            ident_key(&parts[1])
        }
        _ => return,
    };
    if !keys::unique_key_columns_cover(catalog, table, &BTreeSet::from([col])) {
        return;
    }
    if let Some(first) = crate::statements::lookup_bound_query(subquery)
        .items
        .first()
    {
        if let Some(index) = occurrences.matching(first, catalog) {
            let constrained = &mut relations[index].constrained_columns;
            if !constrained.iter().any(|c| c == BOUNDED_VIEW_MARKER) {
                constrained.push(BOUNDED_VIEW_MARKER.to_owned());
            }
        }
    }
}

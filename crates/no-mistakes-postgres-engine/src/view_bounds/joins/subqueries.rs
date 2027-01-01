use super::occurrences::Occurrences;
use crate::statements::{SqlBoundItem, SqlRelationPredicateFact};
use crate::SchemaCatalog;
use no_mistakes_postgres_sql::erased_visit::VisitErased;
use sqlparser::ast::{Expr, GroupByExpr, InTarget, Query, Select, Visitor};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::ControlFlow;

mod in_semi;
use in_semi::{expr_uses_only_outer_bounded, mark_in_subquery_unique_key};

pub(super) fn child_outer_bounded(
    outer_bounded: &BTreeSet<String>,
    items: &[SqlBoundItem],
    bounded: &[bool],
) -> BTreeSet<String> {
    let mut counts = BTreeMap::<String, usize>::new();
    for item in items {
        if let Some(alias) = &item.alias {
            *counts.entry(qualifier_key(alias)).or_default() += 1;
        }
    }
    let mut child = outer_bounded.clone();
    for alias in counts.keys() {
        child.remove(alias);
    }
    for (item, is_bounded) in items.iter().zip(bounded) {
        if !*is_bounded {
            continue;
        }
        if let Some(alias) = &item.alias {
            let key = qualifier_key(alias);
            if counts.get(&key) == Some(&1) {
                child.insert(key);
            }
        }
    }
    child
}

pub(super) fn qualifier_key(raw: &str) -> String {
    if raw.starts_with('"') && raw.ends_with('"') && raw.len() >= 2 {
        raw[1..raw.len() - 1].replace("\"\"", "\"")
    } else {
        raw.to_ascii_lowercase()
    }
}

pub(super) fn group_by_bounded(
    select: &Select,
    bound_query: &crate::statements::SqlBoundQuery,
    bounded: &[bool],
) -> bool {
    let GroupByExpr::Expressions(exprs, modifiers) = &select.group_by else {
        return false;
    };
    if exprs.is_empty() || !modifiers.is_empty() {
        return false;
    }
    !bound_query.group_keys.is_empty()
        && bound_query.group_keys.iter().all(|key| {
            key.constant
                || key
                    .item
                    .is_some_and(|index| bounded.get(index).copied().unwrap_or(false))
        })
}

pub(super) fn collect_select_subqueries<'a>(
    select: &'a Select,
    child_outer: &BTreeSet<String>,
    relations: &mut [&mut SqlRelationPredicateFact],
    occurrences: &Occurrences,
    catalog: &SchemaCatalog,
) -> Vec<&'a Query> {
    let mut collector = SubqueryCollector {
        child_outer,
        relations,
        occurrences,
        catalog,
        queries: Vec::new(),
        depth: 0,
        _lt: std::marker::PhantomData,
    };
    let _ = select.projection.visit_erased(&mut collector);
    let _ = select.selection.visit_erased(&mut collector);
    let _ = select.having.visit_erased(&mut collector);
    let _ = select.qualify.visit_erased(&mut collector);
    let _ = select.distinct.visit_erased(&mut collector);
    let _ = select.group_by.visit_erased(&mut collector);
    for from in &select.from {
        for join in &from.joins {
            let _ = join.join_operator.visit_erased(&mut collector);
        }
    }
    collector
        .queries
        .into_iter()
        // SAFETY: every pointer was captured from `select`, which is borrowed for `'a`.
        .map(|p| unsafe { &*p })
        .collect()
}

struct SubqueryCollector<'a, 'b, 'r> {
    child_outer: &'b BTreeSet<String>,
    relations: &'b mut [&'r mut SqlRelationPredicateFact],
    occurrences: &'b Occurrences,
    catalog: &'b SchemaCatalog,
    queries: Vec<*const Query>,
    depth: usize,
    _lt: std::marker::PhantomData<&'a ()>,
}

impl Visitor for SubqueryCollector<'_, '_, '_> {
    type Break = ();

    fn pre_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
        if self.depth == 0 {
            if let Expr::In {
                expr: lhs,
                target: InTarget::Subquery(subquery),
                negated: false,
                ..
            } = expr
            {
                if expr_uses_only_outer_bounded(lhs, self.child_outer) {
                    mark_in_subquery_unique_key(
                        subquery,
                        self.relations,
                        self.occurrences,
                        self.catalog,
                    );
                }
            }
        }
        ControlFlow::Continue(())
    }

    fn pre_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
        if self.depth == 0 {
            self.queries.push(std::ptr::from_ref(query));
        }
        self.depth += 1;
        ControlFlow::Continue(())
    }

    fn post_visit_query(&mut self, _: &Query) -> ControlFlow<()> {
        self.depth = self.depth.saturating_sub(1);
        ControlFlow::Continue(())
    }
}

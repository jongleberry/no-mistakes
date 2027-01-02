use crate::statements::SqlBoundItem;
use no_mistakes_postgres_sql::erased_visit::VisitErased;
use no_mistakes_postgres_sql::idents::object_name_identity;
use sqlparser::ast::{GroupByExpr, Query, Select, TableFactor, Visitor};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::ControlFlow;

mod in_semi;
pub(super) use in_semi::mark_conjunct_in_semi_joins;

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

pub(super) fn visit_select_subqueries(select: &Select, on_subquery: &mut dyn FnMut(&Query)) {
    let mut visitor = SubqueryVisitor {
        on_subquery,
        depth: 0,
    };
    let _ = select.projection.visit_erased(&mut visitor);
    let _ = select.selection.visit_erased(&mut visitor);
    let _ = select.having.visit_erased(&mut visitor);
    let _ = select.qualify.visit_erased(&mut visitor);
    let _ = select.distinct.visit_erased(&mut visitor);
    let _ = select.group_by.visit_erased(&mut visitor);
    for from in &select.from {
        for join in &from.joins {
            let _ = join.join_operator.visit_erased(&mut visitor);
        }
    }
}

struct SubqueryVisitor<'a> {
    on_subquery: &'a mut dyn FnMut(&Query),
    depth: usize,
}

impl Visitor for SubqueryVisitor<'_> {
    type Break = ();

    fn pre_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
        if self.depth == 0 {
            (self.on_subquery)(query);
        }
        self.depth += 1;
        ControlFlow::Continue(())
    }

    fn post_visit_query(&mut self, _: &Query) -> ControlFlow<()> {
        self.depth = self.depth.saturating_sub(1);
        ControlFlow::Continue(())
    }
}

pub(super) fn select_from_queries<'q>(
    select: &'q Select,
    ctes: &BTreeMap<String, &'q Query>,
) -> Vec<Option<&'q Query>> {
    let mut out = Vec::new();
    for from in &select.from {
        for factor in
            std::iter::once(&from.relation).chain(from.joins.iter().map(|join| &join.relation))
        {
            match factor {
                TableFactor::Derived { subquery, .. } => out.push(Some(subquery.as_ref())),
                TableFactor::Table {
                    name, args: None, ..
                } if name.0.len() == 1 => {
                    out.push(ctes.get(&object_name_identity(name)).copied());
                }
                _ => out.push(None),
            }
        }
    }
    out
}

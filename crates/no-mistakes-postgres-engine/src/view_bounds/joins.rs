use super::BOUNDED_VIEW_MARKER;
mod occurrences;
mod partial_ranges;
mod subqueries;
use crate::statements::{SqlBoundItemKind, SqlBoundQuery, SqlRelationPredicateFact, SqlSelectFact};
use crate::SchemaCatalog;
use no_mistakes_postgres_sql::idents::{ident_key, object_name_identity};
use occurrences::Occurrences;
use sqlparser::ast::{Query, SetExpr, TableFactor};
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct PushedViews(pub(super) Vec<(String, BTreeSet<String>)>);

pub(super) fn project(
    ast_query: &Query,
    bound_query: &SqlBoundQuery,
    selects: &mut [SqlSelectFact],
    catalog: &SchemaCatalog,
    functions: &[String],
    proof: super::LookupProof,
) -> PushedViews {
    let mut relations: Vec<_> = selects
        .iter_mut()
        .flat_map(|select| &mut select.relations)
        .collect();
    let occurrences = Occurrences::new(&relations, catalog);
    let mut pushed = Vec::new();
    let mut ctx = WalkCtx {
        relations: &mut relations,
        occurrences: &occurrences,
        catalog,
        functions,
        proof,
        pushed: &mut pushed,
    };
    ctx.walk_query(ast_query, bound_query, &BTreeSet::new(), &BTreeMap::new());
    PushedViews(pushed)
}

struct WalkCtx<'a, 'r> {
    relations: &'a mut [&'r mut SqlRelationPredicateFact],
    occurrences: &'a Occurrences,
    catalog: &'a SchemaCatalog,
    functions: &'a [String],
    proof: super::LookupProof,
    pushed: &'a mut Vec<(String, BTreeSet<String>)>,
}

impl WalkCtx<'_, '_> {
    fn walk_query<'q>(
        &mut self,
        ast_query: &'q Query,
        bound_query: &SqlBoundQuery,
        outer_bounded: &BTreeSet<String>,
        parent_ctes: &BTreeMap<String, &'q Query>,
    ) -> bool {
        let mut ctes = parent_ctes.clone();
        if let Some(with) = &ast_query.with {
            for cte in &with.cte_tables {
                ctes.insert(ident_key(&cte.alias.name), &cte.query);
            }
        }
        self.walk_body(Some(&ast_query.body), bound_query, outer_bounded, &ctes)
    }

    fn walk_body<'q>(
        &mut self,
        ast_body: Option<&'q SetExpr>,
        bound_query: &SqlBoundQuery,
        outer_bounded: &BTreeSet<String>,
        ctes: &BTreeMap<String, &'q Query>,
    ) -> bool {
        if let Some(SetExpr::Query(inner)) = ast_body {
            return self.walk_query(inner, bound_query, outer_bounded, ctes);
        }
        if let (Some(SetExpr::SetOperation { left, right, .. }), [left_item, right_item]) =
            (ast_body, bound_query.items.as_slice())
        {
            let lb = match &left_item.kind {
                SqlBoundItemKind::Query(q) => self.walk_body(Some(left), q, outer_bounded, ctes),
                _ => false,
            };
            let rb = match &right_item.kind {
                SqlBoundItemKind::Query(q) => self.walk_body(Some(right), q, outer_bounded, ctes),
                _ => false,
            };
            return lb && rb;
        }
        let select_ast = match ast_body {
            Some(SetExpr::Select(select)) => Some(select.as_ref()),
            _ => None,
        };
        let child_asts = select_ast
            .map(|s| select_from_queries(s, ctes))
            .unwrap_or_default();
        let mut items = bound_query.items.clone();
        let matches: Vec<_> = items
            .iter()
            .map(|i| self.occurrences.matching(i, self.catalog))
            .collect();
        let mut bounded: Vec<_> = items
            .iter()
            .enumerate()
            .zip(&matches)
            .map(|((idx, item), matched)| match &item.kind {
                SqlBoundItemKind::Query(inner) => {
                    !item.lateral
                        && item.lateral_reads.is_empty()
                        && item.lateral_qualified_reads.is_empty()
                        && match child_asts.get(idx).copied().flatten() {
                            Some(q) => self.walk_query(q, inner, outer_bounded, ctes),
                            None => self.walk_body(None, inner, outer_bounded, ctes),
                        }
                }
                SqlBoundItemKind::Other => true,
                SqlBoundItemKind::Opaque => false,
                SqlBoundItemKind::Table(_) => matched.is_some_and(|i| {
                    self.relations[i]
                        .constrained_columns
                        .iter()
                        .any(|c| c == BOUNDED_VIEW_MARKER)
                }),
            })
            .collect();

        partial_ranges::mark(&items, &mut bounded, self.functions, self.catalog);
        if bounded.iter().any(|b| *b) || !outer_bounded.is_empty() {
            for (item, matched) in items.iter_mut().zip(&matches) {
                if matches!(item.kind, SqlBoundItemKind::Table(_)) && matched.is_none() {
                    item.kind = SqlBoundItemKind::Opaque;
                }
            }
            (self.proof)(&mut items, &mut bounded, outer_bounded, self.catalog);
            for (matched, is_bounded) in matches.iter().zip(&bounded) {
                if let Some(index) = matched.filter(|_| *is_bounded) {
                    let cols = &mut self.relations[index].constrained_columns;
                    if !cols.iter().any(|c| c == BOUNDED_VIEW_MARKER) {
                        cols.push(BOUNDED_VIEW_MARKER.to_owned());
                    }
                }
            }
        }
        for original in &bound_query.items {
            if let Some(view) = super::view_pushdown::view_target(original, self.catalog) {
                let cols = super::view_pushdown::pushed_columns_for_item(
                    original,
                    &bounded,
                    outer_bounded,
                );
                if !cols.is_empty() {
                    self.pushed.push((view.name.clone(), cols));
                }
            }
        }
        if let Some(select) = select_ast {
            let child_outer = subqueries::child_outer_bounded(outer_bounded, &items, &bounded);
            let sub_queries = subqueries::collect_select_subqueries(
                select,
                &child_outer,
                self.relations,
                self.occurrences,
                self.catalog,
            );
            for sub in sub_queries {
                self.walk_query(
                    sub,
                    &crate::statements::lookup_bound_query(sub),
                    &child_outer,
                    ctes,
                );
            }
        }
        bounded.iter().all(|b| *b)
            || select_ast.is_some_and(|s| subqueries::group_by_bounded(s, bound_query, &bounded))
    }
}

fn select_from_queries<'q>(
    select: &'q sqlparser::ast::Select,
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

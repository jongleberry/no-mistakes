//! Project predicate transformations from the request's already parsed SQL AST.
mod anchors;
mod boolean;
mod cast_sites;
mod comparisons;
mod correlated;
mod cte_scope;
mod expressions;
mod residual;
mod scope;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
use super::select::uses::scope::BaseRel;
use super::value::PlaceholderPositions;
use super::{SqlTransformedColumnClause as Clause, SqlTransformedColumnUseFact};
use cte_scope::QueryScopes;
use scope::base_relations;
use sqlparser::ast::{
    Expr, JoinOperator, Query, Select, SetExpr, Statement, TableFactor, TableWithJoins, Visit,
    Visitor,
};
use std::ops::ControlFlow;

pub(super) fn collect(
    statement: &Statement,
    positions: PlaceholderPositions<'_>,
    tokens: &[sqlparser::tokenizer::TokenWithSpan],
    out: &mut Vec<SqlTransformedColumnUseFact>,
) {
    let _: ControlFlow<()> = statement.visit(&mut Collector {
        ctes: QueryScopes::default(),
        correlated: correlated::Scopes::default(),
        positions,
        tokens,
        out,
    });
}

struct Collector<'a, 'b> {
    ctes: QueryScopes,
    correlated: correlated::Scopes,
    positions: PlaceholderPositions<'a>,
    tokens: &'a [sqlparser::tokenizer::TokenWithSpan],
    out: &'b mut Vec<SqlTransformedColumnUseFact>,
}
impl Collector<'_, '_> {
    fn body(&mut self, body: &SetExpr, ctes: &[String]) {
        match body {
            SetExpr::Select(select) => self.select(select, ctes),
            SetExpr::SetOperation { left, right, .. } => {
                self.body(left, ctes);
                self.body(right, ctes);
            }
            _ => {}
        }
    }
    fn select(&mut self, select: &Select, ctes: &[String]) {
        self.predicates(&select.from, select.selection.as_ref(), ctes);
        if let Some(having) = &select.having {
            expressions::collect(
                having,
                Clause::Having,
                (&base_relations(&select.from, ctes), &[]),
                None,
                self.positions,
                self.tokens,
                self.out,
            );
        }
    }
    fn predicates(&mut self, tables: &[TableWithJoins], selection: Option<&Expr>, ctes: &[String]) {
        let anchors = anchors::collect(tables, selection, ctes, self.positions);
        if let Some(selection) = selection {
            let start = self.out.len();
            let relations = base_relations(tables, ctes);
            self.correlated.register_predicate(selection, &relations);
            self.collect_predicate(selection, Clause::Where, (&relations, &anchors), None);
            residual::mark(tables, selection, ctes, &mut self.out[start..]);
        }
        // ON sees preceding factors in its own join chain, never later joins.
        let mut preceding = Vec::new();
        for table in tables {
            self.correlated
                .register_lateral(&table.relation, &preceding, &[]);
            self.nested_joins(&table.relation, ctes);
            let mut visible = Vec::new();
            scope::push_factor(&table.relation, ctes, &mut visible);
            for join in &table.joins {
                self.nested_joins(&join.relation, ctes);
                self.correlated
                    .register_lateral(&join.relation, &preceding, &visible);
                let mut probed = Vec::new();
                scope::push_factor(&join.relation, ctes, &mut probed);
                scope::push_factor(&join.relation, ctes, &mut visible);
                let probe_scope = matches!(
                    &join.join_operator,
                    JoinOperator::Join(_)
                        | JoinOperator::Inner(_)
                        | JoinOperator::Left(_)
                        | JoinOperator::LeftOuter(_)
                )
                .then_some(probed.as_slice());
                if let Some(expr) = super::select::join_expr(&join.join_operator) {
                    self.correlated.register_predicate(expr, &visible);
                    self.collect_predicate(expr, Clause::Join, (&visible, &anchors), probe_scope);
                }
            }
            preceding.extend(visible);
        }
    }
    fn collect_predicate(
        &mut self,
        predicate: &Expr,
        clause: Clause,
        (relations, anchors): (&[BaseRel], &[anchors::Anchor]),
        probe_scope: Option<&[BaseRel]>,
    ) {
        expressions::collect(
            predicate,
            clause,
            (relations, anchors),
            probe_scope,
            self.positions,
            self.tokens,
            self.out,
        );
        comparisons::collect(
            predicate,
            clause,
            (relations, self.correlated.outer()),
            anchors,
            self.positions,
            self.out,
        );
    }

    fn nested_joins(&mut self, factor: &TableFactor, ctes: &[String]) {
        if let TableFactor::NestedJoin {
            table_with_joins, ..
        } = factor
        {
            self.predicates(std::slice::from_ref(table_with_joins), None, ctes);
        }
    }
}
impl Visitor for Collector<'_, '_> {
    type Break = ();
    fn pre_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
        self.ctes.enter(query);
        self.correlated.enter(query);
        let ctes = self.ctes.visible().to_vec();
        self.body(&query.body, &ctes);
        ControlFlow::Continue(())
    }
    fn post_visit_query(&mut self, _: &Query) -> ControlFlow<()> {
        self.ctes.exit();
        self.correlated.exit();
        ControlFlow::Continue(())
    }
    fn pre_visit_statement(&mut self, statement: &Statement) -> ControlFlow<()> {
        let ctes = self.ctes.visible().to_vec();
        match statement {
            Statement::Update(update) => {
                let mut tables = vec![update.table.clone()];
                if let Some(from) = &update.from {
                    match from {
                        sqlparser::ast::UpdateTableFromKind::BeforeSet(from)
                        | sqlparser::ast::UpdateTableFromKind::AfterSet(from) => {
                            tables.extend(from.iter().cloned())
                        }
                    }
                }
                self.predicates(&tables, update.selection.as_ref(), &ctes);
            }
            Statement::Delete(delete) => {
                let mut tables = match &delete.from {
                    sqlparser::ast::FromTable::WithFromKeyword(from)
                    | sqlparser::ast::FromTable::WithoutKeyword(from) => from.clone(),
                };
                if let Some(using) = &delete.using {
                    tables.extend(using.iter().cloned());
                }
                self.predicates(&tables, delete.selection.as_ref(), &ctes);
            }
            _ => {}
        }
        ControlFlow::Continue(())
    }
}

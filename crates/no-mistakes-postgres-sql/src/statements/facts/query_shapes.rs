mod count;
mod materialized;
mod relation;
mod scope;

use self::scope::Scope;
use super::PreparedStatements;
use crate::erased_visit::VisitErased;
use crate::statement_facts::{SqlQueryShape, SqlQueryShapeFact};
use crate::statements::{bounds::TemporaryRelations, value::PlaceholderPositions, walk_executed};
use sqlparser::ast::{Expr, OrderBy, Query, Select, Spanned, Statement, Visitor};
use sqlparser::tokenizer::{Location, Token, TokenWithSpan};
use std::ops::ControlFlow;

fn candidate_tokens(tokens: &[TokenWithSpan]) -> bool {
    tokens.iter().any(|token| {
        matches!(&token.token, Token::Word(word) if word.value.eq_ignore_ascii_case("materialized")
            || word.value.eq_ignore_ascii_case("count"))
    })
}

pub(super) fn collect(
    statements: &[Statement],
    sources: &super::StatementSources<'_>,
    tokens: &[TokenWithSpan],
    positions: PlaceholderPositions<'_>,
) -> Vec<SqlQueryShapeFact> {
    let source_has_shape = candidate_tokens(tokens);
    if !source_has_shape
        && !sources
            .tokens
            .into_iter()
            .flatten()
            .flatten()
            .any(|tokens| candidate_tokens(tokens))
    {
        return Vec::new();
    }
    let first_gap = sources
        .parse_failures
        .iter()
        .chain(sources.policy.recovery_failures)
        .filter(|failure| failure.statement_unanalyzable)
        .map(|failure| (failure.line as u64, failure.column as u64))
        .min();
    let mut out = Vec::new();
    let mut temporary = TemporaryRelations::for_catalog_reads();
    let mut prepared = PreparedStatements::default();
    for (index, statement) in statements.iter().enumerate() {
        let recovered = sources
            .tokens
            .and_then(|items| items.get(index))
            .and_then(Option::as_ref);
        let has_shape =
            source_has_shape || recovered.is_some_and(|tokens| candidate_tokens(tokens));
        let mut executed = Vec::new();
        walk_executed(statement, &mut executed);
        for executed in executed {
            if has_shape {
                let _ = executed.visit_erased(&mut Collector {
                    out: &mut out,
                    scope: Scope::new(sources.statement_is_complete(index).then_some(&temporary)),
                    positions,
                });
            }
            let reads = temporary.view_relation_reads(executed);
            let incomplete = first_gap.is_some_and(|gap| {
                let start = executed.span().start;
                (start.line, start.column) >= gap || start.line == 0
            });
            temporary.track_pending_ddl(executed, tokens, incomplete);
            prepared.apply(
                statement,
                executed,
                &mut temporary,
                &mut [],
                reads.as_ref(),
                None,
            );
        }
        prepared.record(statement);
    }
    out
}

struct Collector<'a, 'positions> {
    out: &'a mut Vec<SqlQueryShapeFact>,
    scope: Scope<'a>,
    positions: PlaceholderPositions<'positions>,
}

impl Collector<'_, '_> {
    fn push(&mut self, shape: SqlQueryShape, position: Location) {
        self.out.push(SqlQueryShapeFact {
            shape,
            line: position.line.max(1) as usize,
            column: position.column.max(1) as usize,
        });
    }
}

impl Visitor for Collector<'_, '_> {
    type Break = ();

    fn pre_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
        self.scope.enter_query(query);
        if let Some(with) = &query.with {
            for cte in with
                .cte_tables
                .iter()
                .filter(|cte| materialized::is_constant(cte))
            {
                self.push(
                    SqlQueryShape::ConstantMaterializedCte,
                    cte.alias.name.span.start,
                );
            }
        }
        ControlFlow::Continue(())
    }

    fn post_visit_query(&mut self, _: &Query) -> ControlFlow<()> {
        self.scope.leave_query();
        ControlFlow::Continue(())
    }

    fn pre_visit_select(&mut self, select: &Select) -> ControlFlow<()> {
        self.scope.enter_select(select);
        ControlFlow::Continue(())
    }

    fn post_visit_select(&mut self, _: &Select) -> ControlFlow<()> {
        self.scope.leave_input();
        ControlFlow::Continue(())
    }

    fn pre_visit_order_by(&mut self, order: &OrderBy) -> ControlFlow<()> {
        self.scope.enter_order(order);
        ControlFlow::Continue(())
    }

    fn post_visit_order_by(&mut self, order: &OrderBy) -> ControlFlow<()> {
        self.scope.leave_order(order);
        ControlFlow::Continue(())
    }

    fn pre_visit_expr(&mut self, expression: &Expr) -> ControlFlow<()> {
        let Expr::Function(function) = expression else {
            return ControlFlow::Continue(());
        };
        let Some(argument) = count::argument(function) else {
            return ControlFlow::Continue(());
        };
        let shape = if count::is_boolean(argument) {
            Some(SqlQueryShape::CountBooleanExpression)
        } else {
            self.scope
                .input()
                .and_then(|relation| relation.count_column(argument, self.positions))
        };
        if let Some(shape) = shape {
            self.push(shape, function.name.span().start);
        }
        ControlFlow::Continue(())
    }
}

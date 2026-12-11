mod count;
mod relation;

use self::relation::Relation;
use crate::erased_visit::VisitErased;
use crate::idents::unwrap_expr;
use crate::statement_facts::{SqlQueryShape, SqlQueryShapeFact};
use crate::statements::{query_scopes::QueryScopes, value::PlaceholderPositions};
use sqlparser::ast::{
    Cte, CteAsMaterialized, Distinct, Expr, GroupByExpr, Query, Select, SelectItem, SetExpr,
    Spanned, Statement, UnaryOperator, Visitor,
};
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
    let mut out = Vec::new();
    let source_has_shape = candidate_tokens(tokens);
    for (index, statement) in statements.iter().enumerate() {
        let recovered = sources
            .tokens
            .and_then(|items| items.get(index))
            .and_then(Option::as_ref);
        if !source_has_shape && !recovered.is_some_and(|tokens| candidate_tokens(tokens)) {
            continue;
        }
        let mut executed = Vec::new();
        crate::statements::walk_executed(statement, &mut executed);
        for statement in executed {
            let _ = statement.visit_erased(&mut Collector {
                out: &mut out,
                ctes: QueryScopes::default(),
                relations: Vec::new(),
                positions,
                complete: sources.statement_is_complete(index),
            });
        }
    }
    out
}

struct Collector<'a, 'positions> {
    out: &'a mut Vec<SqlQueryShapeFact>,
    ctes: QueryScopes,
    relations: Vec<Option<Relation>>,
    positions: PlaceholderPositions<'positions>,
    complete: bool,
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
        self.ctes.enter(query);
        // A subquery's expressions cannot borrow an outer SELECT's local scope.
        self.relations.push(None);
        if let Some(with) = &query.with {
            for cte in with
                .cte_tables
                .iter()
                .filter(|cte| constant_materialized(cte))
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
        self.ctes.exit();
        self.relations.pop();
        ControlFlow::Continue(())
    }

    fn pre_visit_select(&mut self, select: &Select) -> ControlFlow<()> {
        self.relations.push(
            self.complete
                .then(|| Relation::from_select(select, self.ctes.visible()))
                .flatten(),
        );
        ControlFlow::Continue(())
    }

    fn post_visit_select(&mut self, _: &Select) -> ControlFlow<()> {
        self.relations.pop();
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
            self.relations
                .last()
                .and_then(Option::as_ref)
                .and_then(|relation| relation.count_column(argument, self.positions))
        };
        if let Some(shape) = shape {
            self.push(shape, function.name.span().start);
        }
        ControlFlow::Continue(())
    }
}

fn constant_materialized(cte: &Cte) -> bool {
    let query = &cte.query;
    let SetExpr::Select(select) = &*query.body else {
        return false;
    };
    cte.materialized == Some(CteAsMaterialized::Materialized)
        && query.with.is_none()
        && query.limit_clause.is_none()
        && query.fetch.is_none()
        && query.locks.is_empty()
        && query.order_by.is_none()
        && select.into.is_none()
        && select.from.is_empty()
        && select.selection.is_none()
        && select.having.is_none()
        && select.named_window.is_empty()
        && match &select.distinct {
            Some(Distinct::On(expressions)) => expressions.iter().all(constant),
            _ => true,
        }
        && matches!(&select.group_by, GroupByExpr::Expressions(items, modifiers)
            if items.is_empty() && modifiers.is_empty())
        && !select.projection.is_empty()
        && select.projection.iter().all(|item| match item {
            SelectItem::UnnamedExpr(expr) | SelectItem::ExprWithAlias { expr, .. } => {
                constant(expr)
            }
            _ => false,
        })
}

fn constant(expr: &Expr) -> bool {
    match unwrap_expr(expr) {
        Expr::Value(_) | Expr::TypedString(_) => true,
        Expr::Interval(interval) => constant(&interval.value),
        Expr::Cast { expr, .. }
        | Expr::UnaryOp {
            op: UnaryOperator::Plus | UnaryOperator::Minus,
            expr,
        } => constant(expr),
        _ => false,
    }
}

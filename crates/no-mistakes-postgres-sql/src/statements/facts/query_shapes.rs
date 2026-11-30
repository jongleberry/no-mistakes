use crate::idents::{ident_key, unwrap_expr};
use crate::statement_facts::{SqlQueryShape, SqlQueryShapeFact};
use sqlparser::ast::{
    BinaryOperator, Cte, CteAsMaterialized, DataType, Expr, FunctionArg, FunctionArgExpr,
    FunctionArguments, GroupByExpr, ObjectNamePart::Identifier, Query, SelectItem, SetExpr,
    Spanned, Statement, UnaryOperator, Value, Visit, Visitor,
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
            let _ = statement.visit(&mut Collector(&mut out));
        }
    }
    out
}

struct Collector<'a>(&'a mut Vec<SqlQueryShapeFact>);

impl Collector<'_> {
    fn push(&mut self, shape: SqlQueryShape, position: Location) {
        self.0.push(SqlQueryShapeFact {
            shape,
            line: position.line.max(1) as usize,
            column: position.column.max(1) as usize,
        });
    }
}

impl Visitor for Collector<'_> {
    type Break = ();

    fn pre_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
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

    fn pre_visit_expr(&mut self, expression: &Expr) -> ControlFlow<()> {
        if let Expr::Function(function) = expression {
            if count_boolean(function) {
                self.push(
                    SqlQueryShape::CountBooleanExpression,
                    function.name.span().start,
                );
            }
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

fn count_boolean(function: &sqlparser::ast::Function) -> bool {
    let FunctionArguments::List(arguments) = &function.args else {
        return false;
    };
    if arguments.duplicate_treatment == Some(sqlparser::ast::DuplicateTreatment::Distinct) {
        return false;
    }
    let builtin = match function.name.0.as_slice() {
        [Identifier(name)] => ident_key(name) == "count",
        [Identifier(schema), Identifier(name)] => {
            ident_key(schema) == "pg_catalog" && ident_key(name) == "count"
        }
        _ => false,
    };
    builtin
        && matches!(&arguments.args[..], [FunctionArg::Unnamed(FunctionArgExpr::Expr(expr))]
        if is_boolean(expr))
}

fn is_boolean(expr: &Expr) -> bool {
    match unwrap_expr(expr) {
        Expr::Value(value) => matches!(value.value, Value::Boolean(_)),
        Expr::TypedString(literal) => {
            matches!(literal.data_type, DataType::Boolean | DataType::Bool)
        }
        Expr::Cast {
            data_type: DataType::Boolean | DataType::Bool,
            ..
        }
        | Expr::UnaryOp {
            op: UnaryOperator::Not,
            ..
        }
        | Expr::IsNull(_)
        | Expr::IsNotNull(_)
        | Expr::IsTrue(_)
        | Expr::IsFalse(_)
        | Expr::IsNotTrue(_)
        | Expr::IsNotFalse(_)
        | Expr::IsJson { .. }
        | Expr::IsNormalized { .. }
        | Expr::IsUnknown(_)
        | Expr::IsNotUnknown(_)
        | Expr::AnyOp { .. }
        | Expr::AllOp { .. }
        | Expr::IsDistinctFrom(_, _)
        | Expr::IsNotDistinctFrom(_, _)
        | Expr::Between { .. }
        | Expr::In { .. }
        | Expr::Exists { .. }
        | Expr::Like { .. }
        | Expr::ILike { .. }
        | Expr::SimilarTo { .. } => true,
        Expr::BinaryOp { op, .. } => matches!(
            op,
            BinaryOperator::Eq
                | BinaryOperator::NotEq
                | BinaryOperator::Lt
                | BinaryOperator::LtEq
                | BinaryOperator::Gt
                | BinaryOperator::GtEq
                | BinaryOperator::And
                | BinaryOperator::Or
                | BinaryOperator::PGRegexMatch
                | BinaryOperator::PGRegexIMatch
                | BinaryOperator::PGRegexNotMatch
                | BinaryOperator::PGRegexNotIMatch
                | BinaryOperator::PGLikeMatch
                | BinaryOperator::PGILikeMatch
                | BinaryOperator::PGNotLikeMatch
                | BinaryOperator::PGNotILikeMatch
        ),
        _ => false,
    }
}

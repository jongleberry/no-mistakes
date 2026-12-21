use no_mistakes_postgres_sql::erased_visit_mut::VisitMutErased;
use sqlparser::{
    ast::{Expr, Ident, VisitorMut},
    dialect::PostgreSqlDialect,
    parser::{Parser, ParserError},
    tokenizer::Token,
};
use std::ops::ControlFlow;

pub(super) fn parse(sql: &str) -> Result<Expr, ParserError> {
    let mut parser = Parser::new(&PostgreSqlDialect {}).try_with_sql(sql)?;
    let mut expr = parser.parse_expr()?;
    parser.expect_token(&Token::EOF)?;
    let _ = expr.visit_mut_erased(&mut Normalize);
    Ok(expr)
}

struct Normalize;

impl VisitorMut for Normalize {
    type Break = ();

    fn post_visit_ident(&mut self, ident: &mut Ident) -> ControlFlow<()> {
        if ident.quote_style.is_none() {
            ident.value.make_ascii_lowercase();
        }
        ControlFlow::Continue(())
    }

    fn post_visit_expr(&mut self, expr: &mut Expr) -> ControlFlow<()> {
        // The parsed tree already preserves grouping and operator precedence.
        if let Expr::Nested(inner) = expr {
            *expr = std::mem::replace(inner.as_mut(), Expr::Tuple(Vec::new()));
        }
        ControlFlow::Continue(())
    }
}

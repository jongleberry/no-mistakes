use super::super::literal_sql::LiteralSql;
use syn::{BinOp, Expr, ExprLit, Lit};

pub(super) fn parse(expression: &Expr, concatenate: bool) -> Option<LiteralSql> {
    let mut sql = LiteralSql::new();
    append(&mut sql, expression, concatenate)?;
    Some(sql)
}

fn append(sql: &mut LiteralSql, expression: &Expr, concatenate: bool) -> Option<()> {
    match expression {
        Expr::Lit(ExprLit {
            lit: Lit::Str(literal),
            ..
        }) => {
            let span = literal.span();
            let source_line = span.start().line as u32;
            let token = literal.token().to_string();
            let exact_lines = source_line != span.end().line as u32
                && (token.starts_with('r') || !token.contains('\\'));
            sql.append(&literal.value(), source_line, exact_lines);
        }
        Expr::Paren(expression) => append(sql, &expression.expr, concatenate)?,
        Expr::Binary(expression) if concatenate && matches!(expression.op, BinOp::Add(_)) => {
            append(sql, &expression.left, true)?;
            append(sql, &expression.right, true)?;
        }
        _ => return None,
    }
    Some(())
}

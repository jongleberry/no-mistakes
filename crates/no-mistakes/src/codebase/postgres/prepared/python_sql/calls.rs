use super::super::literal_sql::LiteralSql;
use super::names::{resolve, Binding, Scope};
use crate::codebase::postgres::{EmbeddedSqlCall, EmbeddedSqlKind};
use crate::codebase::ts_source::line_number;
use ruff_python_ast::{Expr, ExprCall};
use ruff_text_size::Ranged;

pub(super) fn executed_call(
    source: &str,
    call: &ExprCall,
    names: &Scope,
) -> Option<EmbeddedSqlCall> {
    let Expr::Attribute(attr) = call.func.as_ref() else {
        return None;
    };
    if attr.attr.as_str() != "execute" {
        return None;
    }
    if !matches!(
        resolve(&attr.value, names),
        Some(Binding::Connection | Binding::Cursor)
    ) {
        return None;
    }
    let literal = query_argument(call).and_then(|query| literal(source, query));
    let range = call.range();
    let (sql_text, sql_source_positions, kind) = match literal {
        Some(sql) => (Some(sql.text), sql.positions, EmbeddedSqlKind::Inline),
        None => (None, Vec::new(), EmbeddedSqlKind::Dynamic),
    };
    Some(EmbeddedSqlCall {
        execution_range: (range.start().to_u32(), range.end().to_u32()),
        line: line_number(source, range.start().to_u32()) as u32,
        callee: "execute".into(),
        kind,
        sql_text,
        sql_source_positions,
        ..Default::default()
    })
}

fn query_argument(call: &ExprCall) -> Option<&Expr> {
    match call.arguments.args.as_slice() {
        [sql] if call.arguments.keywords.is_empty() => Some(sql),
        [] => match call.arguments.keywords.as_slice() {
            [keyword]
                if keyword
                    .arg
                    .as_ref()
                    .is_some_and(|name| name.as_str() == "query") =>
            {
                Some(&keyword.value)
            }
            _ => None,
        },
        _ => None,
    }
}

fn literal(source: &str, query: &Expr) -> Option<LiteralSql> {
    let Expr::StringLiteral(literal) = query else {
        return None;
    };
    let mut sql = LiteralSql::new();
    for part in &literal.value {
        let range = part.content_range();
        let raw = source.get(range.start().to_usize()..range.end().to_usize())?;
        let multiline = raw.contains('\n');
        if multiline && raw != part.as_str() {
            return None;
        }
        let source_line = line_number(source, part.range().start().to_u32()) as u32;
        sql.append(part.as_str(), source_line, multiline);
    }
    Some(sql)
}

use super::super::literal_sql::LiteralSql;
use super::names::{resolve, Binding, Scope};
use super::{Driver, PythonSqlCall};
use crate::{EmbeddedSqlCall, EmbeddedSqlKind};
use no_mistakes_ts_analysis::text::line_number;
use ruff_python_ast::{Expr, ExprCall, Keyword};
use ruff_text_size::Ranged;

pub(super) fn executed_call(source: &str, call: &ExprCall, names: &Scope) -> Option<PythonSqlCall> {
    let Expr::Attribute(attr) = call.func.as_ref() else {
        return None;
    };
    let callee = attr.attr.as_str();
    let driver = match (resolve(&attr.value, names)?, callee) {
        (Binding::Connection(Driver::Psycopg) | Binding::Cursor(Driver::Psycopg), "execute") => {
            Driver::Psycopg
        }
        (Binding::Cursor(Driver::Psycopg2), "execute" | "executemany") => Driver::Psycopg2,
        _ => return None,
    };
    let literal = query_argument(call, callee)
        .and_then(|query| literal(source, query))
        .filter(|sql| callee != "executemany" || !sql.text.contains('%'));
    let range = call.range();
    let (sql_text, sql_source_positions, kind) = match literal {
        Some(sql) => (Some(sql.text), sql.positions, EmbeddedSqlKind::Inline),
        None => (None, Vec::new(), EmbeddedSqlKind::Dynamic),
    };
    Some(PythonSqlCall {
        driver,
        call: EmbeddedSqlCall {
            execution_range: (range.start().to_u32(), range.end().to_u32()),
            line: line_number(source, range.start().to_u32()) as u32,
            callee: callee.into(),
            kind,
            sql_text,
            sql_source_positions,
            ..Default::default()
        },
    })
}

fn query_argument<'a>(call: &'a ExprCall, callee: &str) -> Option<&'a Expr> {
    match (
        callee,
        call.arguments.args.as_slice(),
        call.arguments.keywords.as_slice(),
    ) {
        ("execute", [sql], []) => Some(sql),
        ("execute", [], [keyword]) if keyword_is(keyword, "query") => Some(&keyword.value),
        ("executemany", [sql, vars_list], []) if !matches!(vars_list, Expr::Starred(_)) => {
            Some(sql)
        }
        ("executemany", [sql], [keyword]) if keyword_is(keyword, "vars_list") => Some(sql),
        ("executemany", [], [first, second])
            if keyword_is(first, "query") && keyword_is(second, "vars_list") =>
        {
            Some(&first.value)
        }
        ("executemany", [], [first, second])
            if keyword_is(first, "vars_list") && keyword_is(second, "query") =>
        {
            Some(&second.value)
        }
        _ => None,
    }
}

fn keyword_is(keyword: &Keyword, expected: &str) -> bool {
    keyword
        .arg
        .as_ref()
        .is_some_and(|name| name.as_str() == expected)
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

use super::super::literal_sql::LiteralSql;
use super::names::{resolve, Binding, Scope};
use super::{markers, Driver, PythonSqlCall};
use crate::{EmbeddedSqlCall, EmbeddedSqlKind};
use no_mistakes_postgres_sql::parse::parse_postgres_sql;
use no_mistakes_ts_analysis::text::line_number;
use ruff_python_ast::{Expr, ExprCall};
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
        (Binding::Cursor(Driver::Django), "execute") => Driver::Django,
        (Binding::Cursor(Driver::Psycopg2), "execute" | "executemany") => Driver::Psycopg2,
        _ => return None,
    };
    let literal = query_argument(call, callee, driver).and_then(|(query, binds)| {
        let mut sql = literal(source, query)?;
        if binds {
            markers::translate(&mut sql, driver)?;
            // Rules skip text that does not parse. The driver may still run it, as
            // Psycopg 2 does with `IS %s`, so it is not read rather than passed.
            parse_postgres_sql(&sql.text).ok()?;
        }
        Some(sql)
    });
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

/// The SQL argument, and whether the driver is given bind arguments with it.
/// `None` for a call shape that does not say which argument is which.
fn query_argument<'a>(
    call: &'a ExprCall,
    callee: &str,
    driver: Driver,
) -> Option<(&'a Expr, bool)> {
    let many = callee == "executemany";
    let binds_name = match driver {
        _ if many => "vars_list",
        Driver::Psycopg | Driver::Django => "params",
        Driver::Psycopg2 => "vars",
    };
    let positional = &call.arguments.args;
    if positional.len() > 2 || positional.iter().any(Expr::is_starred_expr) {
        return None;
    }
    let mut query = positional.first();
    let mut binds = positional.get(1);
    for keyword in &call.arguments.keywords {
        // `**kwargs` has no name.
        match keyword.arg.as_ref()?.as_str() {
            "sql" if driver == Driver::Django && query.is_none() => query = Some(&keyword.value),
            "query" if driver != Driver::Django && query.is_none() => query = Some(&keyword.value),
            name if name == binds_name && binds.is_none() => binds = Some(&keyword.value),
            "prepare" | "binary" if driver == Driver::Psycopg => {}
            _ => return None,
        }
    }
    let binds = match binds {
        // `executemany` cannot be called without them.
        None if many => return None,
        _ if many => true,
        binds => binds.is_some_and(|binds| !binds.is_none_literal_expr()),
    };
    Some((query?, binds))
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

use super::names::{resolve, Binding};
use crate::codebase::postgres::{EmbeddedSqlCall, EmbeddedSqlKind};
use crate::codebase::ts_source::line_number;
use no_mistakes_postgres_engine::embedded::EmbeddedSqlSourcePosition;
use rustpython_parser::ast::{Constant, Expr, ExprCall, Ranged};
use std::collections::BTreeMap;

pub(super) fn executed_call(
    source: &str,
    expression: &Expr,
    names: &BTreeMap<String, Binding>,
) -> Option<EmbeddedSqlCall> {
    let Expr::Call(call) = expression else {
        return None;
    };
    let Expr::Attribute(attr) = call.func.as_ref() else {
        return None;
    };
    if attr.attr.as_str() != "execute" {
        return executed_call(source, &attr.value, names);
    }
    if !matches!(
        resolve(&attr.value, names),
        Some(Binding::Connection | Binding::Cursor)
    ) {
        return None;
    }
    let literal = query_argument(call).and_then(|query| literal(source, query));
    let range = call.range;
    let (sql_text, sql_source_positions, kind) = match literal {
        Some((text, positions)) => (Some(text), positions, EmbeddedSqlKind::Inline),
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
    match call.args.as_slice() {
        [sql] if call.keywords.is_empty() => Some(sql),
        [] => match call.keywords.as_slice() {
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

fn literal(source: &str, query: &Expr) -> Option<(String, Vec<EmbeddedSqlSourcePosition>)> {
    let Expr::Constant(constant) = query else {
        return None;
    };
    let Constant::Str(sql) = &constant.value else {
        return None;
    };
    let range = query.range();
    let raw = &source[range.start().to_usize()..range.end().to_usize()];
    let start_line = line_number(source, range.start().to_u32()) as u32;
    let multiline = raw.contains('\n');
    if multiline
        && ![("'''", "'''"), ("\"\"\"", "\"\"\"")]
            .into_iter()
            .any(|(open, close)| {
                raw.strip_prefix(open)
                    .and_then(|value| value.strip_suffix(close))
                    == Some(sql.as_str())
                    && !sql.contains(open)
            })
    {
        return None;
    }
    let positions = sql
        .split('\n')
        .enumerate()
        .map(|(index, _)| EmbeddedSqlSourcePosition {
            sql_line: index as u32 + 1,
            sql_column: 1,
            source_line: start_line + if multiline { index as u32 } else { 0 },
            source_path: None,
        })
        .collect();
    Some((sql.clone(), positions))
}

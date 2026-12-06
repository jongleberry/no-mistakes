use super::{Tracked, RULE_ID};
use crate::codebase::postgres::statements::SqlColumnClause;
use no_mistakes_rule_kernel::finding::RuleFinding;

pub(super) fn sql_finding(file: &str, line: usize, message: &str, target: &str) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: file.to_string(),
        line,
        message: format!("{file}:{line}: {message}"),
        import: None,
        target: Some(target.to_string()),
    }
}

pub(super) fn message(clause: SqlColumnClause, column: &Tracked) -> String {
    let context = match clause {
        SqlColumnClause::Where => format!("WHERE filters {}.{}", column.table, column.column),
        SqlColumnClause::Join => format!("JOIN ON compares {}.{}", column.table, column.column),
        SqlColumnClause::OrderBy => format!(
            "ORDER BY {}.{} sorts by a column generated from {}",
            column.table, column.column, column.source
        ),
    };
    let expression = column
        .function
        .as_ref()
        .map(|function| format!("{function}({})", column.source))
        .unwrap_or_else(|| format!("a configured expression using {}", column.source));
    format!("{context}, which is generated from {expression}; consider using {source} directly with a bound or ordering that preserves the generation expression's semantics and uses an appropriate index", source = column.source)
}

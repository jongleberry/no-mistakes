use super::{try_for_expression_with_offset, EmbeddedSqlSourcePosition, Expansions};
use crate::embedded::{placeholders, unpublished_sql_text};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::Expression;

pub(in crate::embedded) fn for_rendered_expression(
    expr: &Expression<'_>,
    source: &str,
    start: usize,
    line: u32,
    sql: Option<&str>,
) -> Vec<EmbeddedSqlSourcePosition> {
    for_spliced_expression(expr, source, start, line, sql, &Expansions::default())
}

/// `for_rendered_expression` for SQL whose holes `expansions` replaced.
pub(in crate::embedded) fn for_spliced_expression(
    expr: &Expression<'_>,
    source: &str,
    start: usize,
    line: u32,
    sql: Option<&str>,
    expansions: &Expansions,
) -> Vec<EmbeddedSqlSourcePosition> {
    try_for_spliced_expression(expr, source, start, line, sql, expansions).unwrap_or_else(|| {
        let mut positions = Vec::new();
        if let Some(sql) = sql {
            super::pin_unmapped(&mut positions, sql, line);
        }
        positions
    })
}

/// Like [`for_spliced_expression`], returning `None` when `expr` could not be
/// mapped to physical source lines.
pub(in crate::embedded) fn try_for_spliced_expression(
    expr: &Expression<'_>,
    source: &str,
    start: usize,
    line: u32,
    sql: Option<&str>,
    expansions: &Expansions,
) -> Option<Vec<EmbeddedSqlSourcePosition>> {
    let spliced = sql.map(|sql| (expansions, sql));
    let mut positions = try_for_expression_with_offset(expr, source, start, line, 0, spliced)?;
    let Some(sql) = sql.filter(|_| {
        matches!(
            unwrap_ts_wrappers(expr),
            Expression::TaggedTemplateExpression(_)
        )
    }) else {
        return Some(positions);
    };
    let Some(canonical) = unpublished_sql_text(expr) else {
        return Some(positions);
    };
    let binds: Vec<_> = placeholders::markers(sql)
        .map(|(at, internal, _)| {
            (
                internal == placeholders::INTERNAL_BIND,
                sql[at + internal.len()..]
                    .bytes()
                    .take_while(u8::is_ascii_digit)
                    .count(),
            )
        })
        .collect();
    if placeholders::markers(&canonical).count() != binds.len() {
        return Some(positions);
    }
    let mut shifts = Vec::new();
    let (mut cursor, mut sql_line, mut sql_column) = (0, 1, 1);
    for ((at, internal, public), (bind, bind_digits)) in
        placeholders::markers(&canonical).zip(binds)
    {
        advance(&canonical[cursor..at], &mut sql_line, &mut sql_column);
        let digits = canonical[at + internal.len()..]
            .bytes()
            .take_while(u8::is_ascii_digit)
            .count();
        if bind {
            shifts.push((
                sql_line,
                sql_column,
                (public.len() + digits - 1 - bind_digits) as u32,
            ));
        }
        sql_column += (public.len() + digits) as u32;
        cursor = at + internal.len() + digits;
    }
    for position in &mut positions {
        let shift: u32 = shifts
            .iter()
            .filter(|&&(line, column, _)| line == position.sql_line && column < position.sql_column)
            .map(|&(_, _, shift)| shift)
            .sum();
        position.sql_column = position.sql_column.saturating_sub(shift);
    }
    Some(positions)
}

fn advance(text: &str, line: &mut u32, column: &mut u32) {
    for character in text.chars() {
        if character == '\n' {
            *line += 1;
            *column = 1;
        } else {
            *column += 1;
        }
    }
}

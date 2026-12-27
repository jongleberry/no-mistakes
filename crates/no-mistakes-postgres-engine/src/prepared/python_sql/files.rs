//! Bind standalone query parameters without shifting AST or source token spans.
use super::{markers, Driver};
use no_mistakes_postgres_sql::parse::PreparedSql;
use sqlparser::tokenizer::Location;

pub(in super::super) fn file_parameters(source: &str) -> Option<PreparedSql<'_>> {
    let edits = markers::replacements(source, Driver::Psycopg2)?;
    if edits.is_empty() {
        return None;
    }
    let (sql, restore) = rewrite(source, edits);
    let (wrapped, restore_tuple) = rewrite(&sql, markers::in_parameters(&sql));
    PreparedSql::with_mapped_tokens(source, &wrapped, |token| {
        for at in [&mut token.span.start, &mut token.span.end] {
            restore_tuple(at);
            restore(at);
        }
    })
}

fn rewrite(
    source: &str,
    edits: Vec<(std::ops::Range<usize>, String)>,
) -> (String, impl Fn(&mut Location)) {
    let mut sql = String::with_capacity(source.len());
    let mut start = 0;
    let mut line = 1;
    let mut column = 1;
    let mut delta = 0_i64;
    let mut shifts = Vec::new();
    for (range, replacement) in edits {
        let unchanged = &source[start..range.start];
        sql.push_str(unchanged);
        for ch in unchanged.chars() {
            if ch == '\n' {
                line += 1;
                column = 1;
                delta = 0;
            } else {
                column += 1;
            }
        }
        sql.push_str(&replacement);
        column += replacement.len() as u64;
        delta += source[range.clone()].chars().count() as i64 - replacement.len() as i64;
        shifts.push(((line, column), delta));
        start = range.end;
    }
    sql.push_str(&source[start..]);
    let restore = move |at: &mut Location| {
        let end = shifts.partition_point(|(pos, _)| *pos <= (at.line, at.column));
        if let Some(&((line, _), delta)) = shifts[..end].last() {
            if line == at.line {
                at.column = at.column.saturating_add_signed(delta);
            }
        }
    };
    (sql, restore)
}

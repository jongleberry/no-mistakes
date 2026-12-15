use crate::SqlSchemaFileFacts;

/// Yield parser gaps first, followed by any requested copied-column gaps.
pub fn statements(
    file: &SqlSchemaFileFacts,
    check_copied_columns: bool,
) -> impl Iterator<Item = (usize, &str, bool)> {
    statements_except(file, check_copied_columns, |_| false)
}

pub fn statements_except(
    file: &SqlSchemaFileFacts,
    check_copied_columns: bool,
    skip: impl Fn((usize, usize)) -> bool,
) -> impl Iterator<Item = (usize, &str, bool)> {
    let parsed = file
        .unanalyzable_statements
        .iter()
        .filter(move |s| !skip((s.line, s.column)))
        .map(|statement| {
            (
                statement.line,
                statement.head.as_str(),
                statement.valid_unsupported || statement.procedural_body,
            )
        });
    let copied = file.schema_events.iter().filter_map(move |event| {
        (check_copied_columns && event.kind.is_copied_column_like_gap()).then_some((
            event.line,
            "CREATE TABLE LIKE",
            true,
        ))
    });
    parsed.chain(copied)
}

#[cfg(test)]
mod tests;

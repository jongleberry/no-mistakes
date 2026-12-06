use crate::codebase::postgres::SqlSchemaFileFacts;

pub(super) fn for_rule<'a>(
    file: &'a SqlSchemaFileFacts,
    rule_id: &str,
) -> impl Iterator<Item = (usize, &'a str, bool)> {
    let parsed = file.unanalyzable_statements.iter().map(|statement| {
        (
            statement.line,
            statement.head.as_str(),
            statement.valid_unsupported || statement.procedural_body,
        )
    });
    let check_copied_columns = rule_id == "postgres-generated-column-predicates";
    let copied = file
        .schema_events
        .iter()
        .filter_map(move |event| {
            (check_copied_columns && event.kind.is_copied_column_like_gap())
                .then_some((event.line, "CREATE TABLE LIKE", true))
        });
    parsed.chain(copied)
}

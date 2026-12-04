use crate::codebase::postgres::SqlSchemaFileFacts;
use no_mistakes_postgres_sql::schema_state::SqlSchemaEventKind;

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
        .filter_map(move |event| match &event.kind {
            SqlSchemaEventKind::CreateTable(table)
                if check_copied_columns
                    && table
                        .opaque_column_reason
                        .as_deref()
                        .is_some_and(|reason| reason.starts_with("CREATE TABLE LIKE ")) =>
            {
                Some((event.line, "CREATE TABLE LIKE", true))
            }
            _ => None,
        });
    parsed.chain(copied)
}

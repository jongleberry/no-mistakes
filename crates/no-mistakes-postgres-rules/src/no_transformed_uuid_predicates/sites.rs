use no_mistakes_postgres_engine::SqlStatementFileFacts;
use no_mistakes_postgres_sql::statements::{SqlFactSite, SqlTransformedColumnUseFact};
use no_mistakes_rule_kernel::paths::relative_slash_path;
use std::path::Path;

pub type Site = (
    String,
    Option<usize>,
    (usize, usize),
    Option<(String, bool, usize)>,
    Vec<u32>,
);

pub fn project(
    root: &Path,
    file: &SqlStatementFileFacts,
    index: usize,
    execution: usize,
    use_: &SqlTransformedColumnUseFact,
) -> Site {
    let position = file
        .variant_locations
        .as_ref()
        .and_then(|locations| locations.position(SqlFactSite::TransformedExpression(index)));
    let path = position
        .and_then(|position| position.source_path.as_deref())
        .unwrap_or(&file.path);
    (
        relative_slash_path(root, path),
        position.and_then(|position| position.source_offset),
        use_.expression_site,
        file.variant_locations
            .as_ref()
            .map(|locations| {
                (
                    relative_slash_path(root, &file.path),
                    true,
                    locations.call_index,
                )
            })
            .or_else(|| {
                (file
                    .path
                    .extension()
                    .is_none_or(|extension| extension != "sql"))
                .then(|| (relative_slash_path(root, &file.path), false, execution))
            }),
        file.variant_locations
            .as_ref()
            .and_then(|locations| {
                locations
                    .grouping_invocations
                    .get(&SqlFactSite::TransformedExpression(index))
            })
            .cloned()
            .unwrap_or_default(),
    )
}

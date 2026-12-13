use crate::config::v2::schema::RuleDef;
use no_mistakes_postgres_engine::SchemaCoverageCategory as Category;

fn checks(rule: &RuleDef, kind: &str) -> bool {
    rule.options
        .get("objects")
        .and_then(serde_yaml::Value::as_sequence)
        .map_or(kind == "table", |kinds| {
            kinds.iter().any(|value| value.as_str() == Some(kind))
        })
}

pub(in crate::codebase::postgres::catalog_checks) fn checks_column_comments(
    rule: &RuleDef,
) -> bool {
    rule.rule == "postgres-required-comments" && checks(rule, "column")
}

pub(super) fn checks_views(rule: &RuleDef) -> bool {
    rule.rule == "postgres-required-comments"
        && (checks(rule, "view") || checks(rule, "materialized-view"))
}

// LIKE copies column evidence, never a table comment. Ordering rows may
// complete column inventory but they cannot establish either comment.
pub(super) fn categories(rule: &RuleDef) -> &'static [Category] {
    use Category::{ColumnComments, Columns, Partitions, TableComments};
    match (checks(rule, "table"), checks_column_comments(rule)) {
        (true, true) => &[Partitions, Columns, TableComments, ColumnComments],
        (false, true) => &[Partitions, Columns, ColumnComments],
        // Conditional view creation and moves are recorded against the
        // projected output inventory. Keep those gaps for view consumers.
        (true, false) if checks_views(rule) => &[Partitions, Columns, TableComments],
        (false, false) if checks_views(rule) => &[Partitions, Columns],
        (true, false) => &[Partitions, TableComments],
        (false, false) => &[Partitions],
    }
}

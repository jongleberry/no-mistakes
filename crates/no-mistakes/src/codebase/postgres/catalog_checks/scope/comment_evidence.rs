use crate::config::v2::schema::RuleDef;
use no_mistakes_postgres_engine::SchemaCoverageCategory as Category;

pub(in crate::codebase::postgres::catalog_checks) fn checks(rule: &RuleDef, kind: &str) -> bool {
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

pub(super) fn categories(rule: &RuleDef) -> &'static [Category] {
    no_mistakes_postgres_engine::catalog_checks::comment_categories(
        checks(rule, "table"),
        checks_column_comments(rule),
        checks_views(rule),
    )
}

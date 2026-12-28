use crate::{EmbeddedSqlOptions, SqlIdentifierAssertion, TrustedSqlTag};
use serde::Deserialize;
use std::{path::Path, sync::Arc};

/// Rules whose `schemaCatalogPath` is loaded for the request.
///
/// Schema-only rules append their ids here. This is not an alias of
/// `PREPARED_EMBEDDED_SQL_RULE_IDS` in the core configuration schema.
#[doc(hidden)]
pub const SCHEMA_CATALOG_RULE_IDS: &[&str] = &[
    "postgres-lock-written-rows-only",
    "postgres-column-check-constraints",
    "postgres-polymorphic-target",
    "postgres-relational-storage",
    "postgres-catalog-counts",
    "postgres-column-requires-trigger",
    "postgres-conflict-ordering",
    "postgres-lock-ordering",
    "postgres-required-comments",
    "postgres-materialized-view-shape",
    "postgres-redundant-index",
    "postgres-duplicate-function-body",
    "postgres-table-shape",
    "postgres-status-with-lifecycle-timestamps",
    "postgres-object-naming",
    "postgres-column-naming",
    "postgres-finite-text-columns",
    "postgres-sql-shape-policy",
    "postgres-array-columns",
    "postgres-key-column-types",
    "postgres-indexed-predicates",
    "postgres-no-transformed-uuid-predicates",
    "postgres-required-predicates",
    "postgres-explicit-columns",
    "postgres-generated-column-predicates",
    "postgres-no-generated-column-writes",
    "postgres-bounded-statements",
    "postgres-json-relation-ids",
    "postgres-grouping-not-aggregation",
    "postgres-no-duplicate-keyed-lookups",
    "postgres-idempotent-insert",
];

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct EmbeddedSqlRuleOptions {
    pub import_specifier: Option<String>,
    pub executor_names: Vec<String>,
    pub extra_executor_names: Option<Vec<String>>,
    pub exclude_executor_names: Vec<String>,
    pub executor_factory_names: Vec<String>,
    #[serde(default)]
    pub executor_syntax: crate::options::ExecutorSyntax,
    pub executor_type_names: Vec<String>,
    pub transaction_executor_type_names: Vec<String>,
    pub executor_option_properties: Vec<String>,
    pub executor_options: Vec<crate::ExecutorOption>,
    pub trusted_sql_tags: Vec<TrustedSqlTag>,
    pub sql_literal_helpers: Vec<String>,
    /// Read only by the two lock-comment rules, which validate it.
    pub library_functions: Vec<crate::options::LibraryFunction>,
    pub raw_sql_tags: Vec<TrustedSqlTag>,
    pub sql_identifier_assertions: Vec<SqlIdentifierAssertion>,
    pub include: Vec<String>,
    pub test_globs: Vec<String>,
    pub helper_roots: Vec<String>,
    pub checks: serde_json::Value,
    pub banned_shapes: Vec<String>,
    pub report_raw_sql_literals: bool,
    pub exclude: Vec<String>,
    /// Read only by `postgres-explain-write-rollback`, which validates it.
    pub transaction_factories: serde_json::Value,
}

pub fn load_schema_catalogs(
    root: &Path,
    sources: &dyn no_mistakes_ts_analysis::source_access::SourceAccess,
    paths: &[String],
) -> std::collections::BTreeMap<String, Result<Arc<super::SchemaCatalog>, Arc<anyhow::Error>>> {
    paths
        .iter()
        .map(|path| {
            let catalog = super::SchemaCatalog::load(root, path, sources)
                .map(Arc::new)
                .map_err(Arc::new);
            (path.clone(), catalog)
        })
        .collect()
}

pub fn base_profile(options: &EmbeddedSqlRuleOptions) -> EmbeddedSqlOptions {
    EmbeddedSqlOptions::configured(
        options.import_specifier.as_deref().unwrap_or_default(),
        &options.executor_names,
    )
    .with_extra_executor_names(options.extra_executor_names.as_deref())
    .with_exclude_executor_names(&options.exclude_executor_names)
    .with_executor_syntax(&options.executor_syntax)
    .with_scoped_executors(
        &options.executor_factory_names,
        &options.executor_type_names,
    )
    .with_executor_option_properties(&options.executor_option_properties)
    .with_executor_options(&options.executor_options)
    .with_trusted_sql_tags(&options.trusted_sql_tags)
}

pub fn with_identifier_options(
    profile: EmbeddedSqlOptions,
    rule_id: &str,
    options: &EmbeddedSqlRuleOptions,
) -> EmbeddedSqlOptions {
    if [
        "postgres-no-test-state-mutation",
        "postgres-bounded-statements",
    ]
    .contains(&rule_id)
    {
        profile
            .with_sql_identifier_assertions(&options.sql_identifier_assertions)
            .with_raw_sql_tags(&options.raw_sql_tags)
    } else {
        profile
    }
}

pub fn supports_non_ts(rule_id: &str) -> bool {
    matches!(
        rule_id,
        "postgres-bounded-statements"
            | "postgres-explicit-columns"
            | "postgres-no-offset"
            | "postgres-indexed-predicates"
            | "postgres-no-transformed-uuid-predicates"
    )
}

/// These rules admit Rust SQLx in addition to TS/JS, but no other driver.
pub fn admits_sqlx_rule(rule_id: &str, profile: &EmbeddedSqlOptions) -> bool {
    matches!(
        rule_id,
        "postgres-no-unbounded-sql-identifier"
            | "postgres-sql-statement-policy"
            | "postgres-required-predicates"
            | "postgres-grouping-not-aggregation"
            | "postgres-no-duplicate-keyed-lookups"
            | "postgres-no-test-state-mutation"
            | "postgres-sql-shape-policy"
            | "postgres-idempotent-insert"
            | "postgres-conflict-ordering"
            | "postgres-no-generated-column-writes"
            | "postgres-json-relation-ids"
            | "postgres-lock-written-rows-only"
            | "postgres-require-query-annotation"
            | "postgres-lock-inventory"
            | "postgres-lock-reason"
            | "postgres-lock-ordering"
    ) && profile.import_specifier == "sqlx"
        && !profile.executor_names.is_empty()
}

pub fn include(rule_id: &str, options: &EmbeddedSqlRuleOptions) -> Vec<String> {
    if rule_id == "postgres-no-test-state-mutation" {
        options
            .test_globs
            .iter()
            .chain(&options.helper_roots)
            .cloned()
            .collect()
    } else {
        options.include.clone()
    }
}

#[cfg(test)]
mod tests;

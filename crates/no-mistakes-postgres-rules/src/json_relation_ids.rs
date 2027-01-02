use no_mistakes_postgres_engine::{
    AllowEntry, AllowList, EmbeddedSqlOptions, PostgresSchemaOptions, TrustedSqlTag,
};
use no_mistakes_rule_kernel::path_filter::GlobMatcher;
use regex::Regex;
use serde::Deserialize;
use std::collections::BTreeMap;

pub mod compile;
pub mod fingerprint;
pub mod scan;
mod unread;

pub use compile::compile_options;
pub use fingerprint::scan as scan_fingerprints;
pub use scan::{bind_allow_list, json_finding, suppress_allowed};
pub use unread::{unknown_explain_sites, unread_findings, written_statements, JsonColumns};

pub const RULE_ID: &str = "postgres-json-relation-ids";

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RuleOptions {
    pub schema_catalog_path: String,
    pub id_key_pattern: Option<String>,
    pub key_column_map: BTreeMap<String, String>,
    pub fingerprint_name_pattern: Option<String>,
    pub allow: Vec<AllowEntry>,
    pub include: Vec<String>,
    pub exclude: Vec<String>,
    pub sql_include: Vec<String>,
    pub sql_include_locked: bool,
    pub import_specifier: String,
    pub executor_names: Vec<String>,
    pub extra_executor_names: Option<Vec<String>>,
    pub exclude_executor_names: Vec<String>,
    pub executor_factory_names: Vec<String>,
    pub executor_type_names: Vec<String>,
    pub trusted_sql_tags: Vec<TrustedSqlTag>,
}

pub struct CompiledOptions {
    pub allow: AllowList,
    pub schema_catalog_path: String,
    pub id_key_pattern: Option<Regex>,
    pub key_column_map: BTreeMap<String, String>,
    pub fingerprint_name_pattern: Option<Regex>,
    pub include: GlobMatcher,
    pub exclude: GlobMatcher,
    pub schema: PostgresSchemaOptions,
    pub embedded: EmbeddedSqlOptions,
}

impl CompiledOptions {
    pub fn includes(&self, rel: &str, sql: bool, indexable: bool) -> bool {
        if !self.exclude.is_empty() && self.exclude.is_match(rel) {
            return false;
        }
        if rel.ends_with(".sql") {
            return sql;
        }
        indexable && (self.include.is_empty() || self.include.is_match(rel))
    }
}

//! SQL statement, clause, setting, transaction and plan-evidence policy.
use no_mistakes_postgres_engine::{EmbeddedSqlOptions, PostgresSchemaOptions};
use no_mistakes_postgres_sql::SqlPolicyClause;
use serde::Deserialize;
use std::collections::HashSet;

mod clauses;
mod compile;
pub mod plan_evidence;
#[cfg(test)]
#[path = "sql_statement_policy/plan_manifest_config_tests.rs"]
mod plan_manifest_config_tests;
#[cfg(test)]
#[path = "sql_statement_policy/plan_manifest_directory_tests.rs"]
mod plan_manifest_directory_tests;
#[cfg(test)]
#[path = "sql_statement_policy/plan_manifest_finding_tests.rs"]
mod plan_manifest_finding_tests;
#[cfg(test)]
mod plan_manifest_tests;
#[cfg(test)]
#[path = "sql_statement_policy/plan_manifest_verdict_tests.rs"]
mod plan_manifest_verdict_tests;
mod raw_sql;
mod scan;
#[cfg(test)]
mod tests;
mod verdicts;

pub use compile::compile_with_scope;
pub use no_mistakes_postgres_engine::sql_statement_policy::RULE_ID;
pub use raw_sql::{raw_sql_literal_finding, RawSqlExemptCall};
pub use scan::{schema_findings, statement_findings, unanalyzable};
pub use verdicts::{checks, classify_plan_evidence, judge, PlanEvidenceCheck};

const DEFAULT_BANNED: &[&str] = &[
    "CREATE TABLE",
    "ALTER TABLE",
    "CREATE INDEX",
    "CREATE VIEW",
    "TRUNCATE",
    "DROP INDEX",
    "DROP VIEW",
];

#[derive(Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub include: Vec<String>,
    pub exclude: Vec<String>,
    pub sql_include: Vec<String>,
    #[serde(default)]
    pub sql_include_locked: bool,
    pub banned_statements: Vec<String>,
    pub banned_settings: Vec<String>,
    pub plan_evidence: Option<plan_evidence::Options>,
    pub banned_clauses: Vec<String>,
    pub single_statement_transactions: bool,
    pub report_raw_sql_literals: bool,
    pub raw_sql_exempt_calls: Vec<RawSqlExemptCall>,
    pub import_specifier: String,
    pub executor_names: Vec<String>,
    pub extra_executor_names: Option<Vec<String>>,
    pub exclude_executor_names: Vec<String>,
    pub executor_factory_names: Vec<String>,
    pub executor_type_names: Vec<String>,
    pub trusted_sql_tags: Vec<no_mistakes_postgres_engine::TrustedSqlTag>,
    pub unanalyzable_sql: String,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            include: Vec::new(),
            exclude: Vec::new(),
            sql_include: Vec::new(),
            sql_include_locked: false,
            banned_statements: DEFAULT_BANNED.iter().map(|kind| (*kind).into()).collect(),
            banned_settings: Vec::new(),
            plan_evidence: None,
            banned_clauses: Vec::new(),
            single_statement_transactions: false,
            report_raw_sql_literals: false,
            raw_sql_exempt_calls: Vec::new(),
            import_specifier: String::new(),
            executor_names: Vec::new(),
            extra_executor_names: None,
            exclude_executor_names: Vec::new(),
            executor_factory_names: Vec::new(),
            executor_type_names: Vec::new(),
            trusted_sql_tags: Vec::new(),
            unanalyzable_sql: String::new(),
        }
    }
}

pub struct CompiledOptions {
    pub schema: PostgresSchemaOptions,
    pub embedded: EmbeddedSqlOptions,
    pub fail_unanalyzable: bool,
    pub advise_unanalyzable: bool,
    pub plan_evidence: Option<plan_evidence::Compiled>,
    pub report_raw_sql_literals: bool,
    pub raw_sql_exempt_calls: Vec<RawSqlExemptCall>,
    pub(crate) banned: HashSet<String>,
    pub(crate) settings: HashSet<String>,
    pub(crate) clauses: HashSet<SqlPolicyClause>,
    pub(crate) single_statement_transactions: bool,
}

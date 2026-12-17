use no_mistakes_postgres_sql::idents::parse_relation_identity;
use no_mistakes_postgres_sql::SqlSchemaFileFacts;
use no_mistakes_rule_kernel::allow_usage::AllowUsage;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::source_access::RuleSources;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

mod compile;
pub use compile::{compile_options, CompiledOptions};

pub mod allow;
pub mod catalog;
pub mod findings;
mod migration_definitions;
mod options;
pub mod redundancy;
pub mod scan;
pub mod twins;

pub use options::RuleOptions;

pub const RULE_ID: &str = "postgres-redundant-index";
pub const DEFAULT_ALLOW_DIRECTIVE: &str = "redundant-index-allow";

#[derive(Debug)]
pub struct Options {
    pub allow_directive: String,
    pub allowed_indexes: BTreeSet<String>,
    pub allowed_index_entries: Vec<String>,
    pub usage: AllowUsage,
    pub sql_allowed_index_names: BTreeMap<String, Vec<String>>,
    pub detect_repeated_definitions: bool,
    pub migration_runner: MigrationRunner,
}

/// How the migration runner maps files onto connections and transactions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MigrationRunner {
    pub session: RunnerSession,
    pub transaction: RunnerTransaction,
}

/// `shared`: one connection runs every file. `perFile`: each file has its own connection.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RunnerSession {
    #[default]
    Shared,
    PerFile,
}

/// `none`: files control their own transactions. `perFile`: an implicit `BEGIN ... COMMIT`
/// wraps each file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RunnerTransaction {
    #[default]
    None,
    PerFile,
}

impl Default for Options {
    fn default() -> Self {
        Self::new("", std::iter::empty::<String>(), false)
    }
}

impl Options {
    pub fn new(
        allow_directive: &str,
        allowed_indexes: impl IntoIterator<Item = String>,
        detect_repeated_definitions: bool,
    ) -> Self {
        let allowed_index_entries: Vec<String> = allowed_indexes.into_iter().collect();
        let allowed_indexes: BTreeSet<String> = allowed_index_entries.iter().cloned().collect();
        let usage = AllowUsage::new(allowed_index_entries.len());
        let mut sql_allowed_index_names = BTreeMap::<String, Vec<String>>::new();
        for name in &allowed_indexes {
            if let Some(identity) = parse_relation_identity(name) {
                sql_allowed_index_names
                    .entry(identity)
                    .or_default()
                    .push(name.clone());
            }
        }
        Self {
            allow_directive: if allow_directive.is_empty() {
                DEFAULT_ALLOW_DIRECTIVE.to_string()
            } else {
                allow_directive.to_string()
            },
            allowed_indexes,
            allowed_index_entries,
            usage,
            sql_allowed_index_names,
            detect_repeated_definitions,
            migration_runner: MigrationRunner::default(),
        }
    }
}

pub fn evaluate(
    root: &Path,
    facts: &[&SqlSchemaFileFacts],
    sources: &impl RuleSources,
    opts: &Options,
) -> Vec<RuleFinding> {
    scan::evaluate(root, facts, sources, opts)
}

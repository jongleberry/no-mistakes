use no_mistakes_postgres_sql::idents::parse_relation_identity;
use no_mistakes_postgres_sql::SqlSchemaFileFacts;
use no_mistakes_rule_kernel::config_entries::{entry_indexes, ConfigEntries};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::source_access::RuleSources;
use std::collections::BTreeMap;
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

#[derive(Clone, Debug)]
pub struct Options {
    pub allow_directive: String,
    /// Each entry with its index in the option list.
    pub allowed_indexes: BTreeMap<String, usize>,
    pub config: ConfigEntries,
    pub sql_allowed_index_names: BTreeMap<String, Vec<String>>,
    pub detect_repeated_definitions: bool,
    pub migration_runner: MigrationRunner,
    /// The schema of a relation that a migration names without one.
    pub default_schema: String,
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
        let allowed_indexes = entry_indexes(&allowed_indexes.into_iter().collect::<Vec<_>>());
        let mut sql_allowed_index_names = BTreeMap::<String, Vec<String>>::new();
        for name in allowed_indexes.keys() {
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
            config: ConfigEntries::default(),
            sql_allowed_index_names,
            detect_repeated_definitions,
            migration_runner: MigrationRunner::default(),
            default_schema: "public".to_string(),
        }
    }
}

pub fn evaluate(
    root: &Path,
    facts: &[&SqlSchemaFileFacts],
    sources: &impl RuleSources,
    opts: &Options,
    audit_stale_allowlist: bool,
) -> Vec<RuleFinding> {
    scan::evaluate(root, facts, sources, opts, audit_stale_allowlist)
}

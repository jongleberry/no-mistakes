//! Apply test isolation policy to prepared PostgreSQL operations.
use anyhow::{bail, Result};
use no_mistakes_postgres_engine::no_test_state_mutation::{operations, Operation};
use no_mistakes_postgres_engine::{EmbeddedSqlOptions, SqlIdentifierAssertion, TrustedSqlTag};
use no_mistakes_postgres_sql::{statement_facts::SqlFactSite, SqlStatementFileFacts};
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde::Deserialize;

pub const RULE_ID: &str = "postgres-no-test-state-mutation";

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub test_globs: Vec<String>,
    pub helper_roots: Vec<String>,
    pub import_specifier: String,
    pub executor_names: Vec<String>,
    pub extra_executor_names: Option<Vec<String>>,
    pub exclude_executor_names: Vec<String>,
    pub executor_factory_names: Vec<String>,
    pub executor_type_names: Vec<String>,
    pub trusted_sql_tags: Vec<TrustedSqlTag>,
    pub raw_sql_tags: Vec<TrustedSqlTag>,
    pub sql_identifier_assertions: Vec<SqlIdentifierAssertion>,
    pub unanalyzable_sql: String,
}

pub struct CompiledOptions {
    pub embedded: EmbeddedSqlOptions,
    pub fail_unanalyzable: bool,
    pub advise_unanalyzable: bool,
}

pub fn compile_with_scope<S>(
    options: &Options,
    scope: impl FnOnce() -> Result<S>,
) -> Result<(S, CompiledOptions)> {
    if options.test_globs.is_empty() {
        bail!("{RULE_ID}: testGlobs must list at least one test-file glob");
    }
    let scope = scope()?;
    let compiled = CompiledOptions {
        embedded: EmbeddedSqlOptions::configured(
            &options.import_specifier,
            &options.executor_names,
        )
        .with_extra_executor_names(options.extra_executor_names.as_deref())
        .with_exclude_executor_names(&options.exclude_executor_names)
        .with_scoped_executors(
            &options.executor_factory_names,
            &options.executor_type_names,
        )
        .with_trusted_sql_tags(&options.trusted_sql_tags)
        .with_sql_identifier_assertions(&options.sql_identifier_assertions)
        .with_raw_sql_tags(&options.raw_sql_tags),
        fail_unanalyzable: no_mistakes_postgres_engine::rule_options::fail_unanalyzable_sql(
            RULE_ID,
            &options.unanalyzable_sql,
        )?,
        advise_unanalyzable: options
            .unanalyzable_sql
            .trim()
            .eq_ignore_ascii_case("advise"),
    };
    Ok((scope, compiled))
}

fn mutations(facts: &SqlStatementFileFacts) -> impl Iterator<Item = (SqlFactSite, usize, &str)> {
    operations(facts).filter_map(|(site, line, operation)| {
        let name = match operation {
            Operation::Statement(kind) if banned_kind(kind) => kind,
            Operation::Setting("session_replication_role") => "session_replication_role",
            Operation::Sleep => "pg_sleep",
            _ => return None,
        };
        Some((site, line, name))
    })
}

pub fn violates(facts: &SqlStatementFileFacts) -> bool {
    mutations(facts).next().is_some()
}

pub fn evaluate(
    file: &str,
    facts: &SqlStatementFileFacts,
    mut emit: impl FnMut(SqlFactSite, RuleFinding),
) {
    for (site, line, operation) in mutations(facts) {
        emit(site, finding(file, line, operation));
    }
}

fn banned_kind(kind: &str) -> bool {
    if kind == "TRUNCATE" || kind == "ALTER SYSTEM" {
        return true;
    }
    let Some((verb, object)) = kind.split_once(' ') else {
        return false;
    };
    matches!(verb, "CREATE" | "ALTER" | "DROP")
        && matches!(
            object,
            "DATABASE"
                | "SCHEMA"
                | "TABLE"
                | "VIEW"
                | "MATERIALIZED VIEW"
                | "TRIGGER"
                | "FUNCTION"
                | "PROCEDURE"
                | "INDEX"
                | "TYPE"
        )
}

fn finding(file: &str, line: usize, operation: &str) -> RuleFinding {
    let line = line.max(1);
    RuleFinding {
        causes: Vec::new(),
        rule: RULE_ID.into(),
        file: file.into(),
        line,
        message: format!(
            "{file}:{line}: executed test SQL uses {operation}; keep tests isolated: run migrations before the suite or inject a throwing executor for failure tests"
        ),
        import: None,
        target: Some(operation.into()),
        uncovered_lines: Vec::new(),
    }
}

/// A call whose SQL text is unknown.
pub fn unknown(file: &str, line: usize) -> RuleFinding {
    unjudged(
        file,
        line,
        "is not statically recoverable",
        "pass a SQL literal or trusted tagged template",
    )
}

/// Executed SQL whose text is known but does not parse.
pub fn unparsed(file: &str, line: usize) -> RuleFinding {
    unjudged(
        file,
        line,
        "could not be parsed",
        "rewrite it as parseable SQL",
    )
}

fn unjudged(file: &str, line: usize, problem: &str, fix: &str) -> RuleFinding {
    let line = line.max(1);
    RuleFinding {
        causes: Vec::new(),
        rule: RULE_ID.into(),
        file: file.into(),
        line,
        message: format!(
            "{file}:{line}: executed test SQL {problem}, so database state mutation cannot be ruled out; {fix}"
        ),
        import: None,
        target: Some("unanalyzable-sql".into()),
        uncovered_lines: Vec::new(),
    }
}

#[cfg(test)]
mod tests;

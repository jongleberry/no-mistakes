//! Duplicate keyed lookups and whole-row view checks over prepared SQL facts.
mod compile;
pub use compile::{compile_selection, Selection};

mod view_report;
pub mod views;
use anyhow::Result;
use no_mistakes_postgres_engine::{rule_options::fail_unanalyzable_sql, EmbeddedSqlOptions};
use serde::Deserialize;
pub use view_report::{ViewEvent, ViewReport, CHECK};
#[cfg(test)]
mod tests;
pub const RULE_ID: &str = "postgres-no-duplicate-keyed-lookups";

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Options {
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
    pub executor_option_properties: Vec<String>,
    pub trusted_sql_tags: Vec<no_mistakes_postgres_engine::TrustedSqlTag>,
    pub unanalyzable_sql: String,
    pub schema_catalog_path: String,
    pub views: Option<views::Options>,
}

pub struct CompiledOptions {
    pub embedded: EmbeddedSqlOptions,
    pub fail_unanalyzable: bool,
    pub advise_unanalyzable: bool,
    view_classification: Option<views::Classification>,
}

pub fn compile_options(opts: &Options) -> Result<CompiledOptions> {
    Ok(CompiledOptions {
        view_classification: views::Classification::compile(
            opts.views.as_ref(),
            &opts.schema_catalog_path,
        )?,
        embedded: EmbeddedSqlOptions::configured(&opts.import_specifier, &opts.executor_names)
            .with_extra_executor_names(opts.extra_executor_names.as_deref())
            .with_exclude_executor_names(&opts.exclude_executor_names)
            .with_scoped_executors(&opts.executor_factory_names, &opts.executor_type_names)
            .with_executor_option_properties(&opts.executor_option_properties)
            .with_trusted_sql_tags(&opts.trusted_sql_tags),
        fail_unanalyzable: fail_unanalyzable_sql(RULE_ID, &opts.unanalyzable_sql)?,
        advise_unanalyzable: opts.unanalyzable_sql.trim().eq_ignore_ascii_case("advise"),
    })
}

use no_mistakes_postgres_engine::statements::SqlDuplicateKeyedLookupFact;
use no_mistakes_postgres_engine::{EmbeddedSqlCall, SqlBranchJudgment, SqlStatementFileFacts};
use no_mistakes_rule_kernel::finding::RuleFinding;
pub const DUPLICATE_CHECK: &str = "duplicate-keyed-lookups";
pub fn judge(statement: &SqlStatementFileFacts) -> SqlBranchJudgment {
    if statement.duplicate_keyed_lookups.is_empty() {
        SqlBranchJudgment::clear()
    } else {
        SqlBranchJudgment::violation(true)
    }
}
pub fn finding(
    file: &str,
    lookup: &SqlDuplicateKeyedLookupFact,
    first_file: Option<&str>,
    caller: Option<usize>,
) -> RuleFinding {
    let line = lookup.line.max(1);
    let first_line = lookup.first_line.max(1);
    let first = first_file.map_or_else(
        || format!("line {first_line}"),
        |path| format!("{path}:{first_line}"),
    );
    let context = caller.map_or_else(String::new, |line| {
        format!(" in SQL executed at {file}:{line}")
    });
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_owned(),
        file: file.to_owned(),
        line,
        message: format!(
            "{file}:{line}: duplicate keyed lookup of `{}` on `{}` (already looked up at {first}{context}). Verify that consolidation preserves row multiplicity and unmatched rows.",
            lookup.relation, lookup.key_display
        ),
        import: None,
        target: Some(lookup.relation.clone()),
    }
}

/// A call whose SQL text is unknown.
pub fn unanalyzable_call(file: &str, call: &EmbeddedSqlCall) -> RuleFinding {
    unanalyzable(
        file,
        call.line.max(1) as usize,
        "executed SQL is not statically recoverable",
        "pass static SQL",
    )
}

/// SQL whose text is known but does not parse.
pub fn unparsed(file: &str, line: usize) -> RuleFinding {
    unanalyzable(
        file,
        line,
        "SQL could not be parsed",
        "rewrite it as parseable SQL,",
    )
}

fn unanalyzable(file: &str, line: usize, problem: &str, fix: &str) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_owned(),
        file: file.to_owned(),
        line,
        message: format!(
            "{file}:{line}: {problem}, so duplicate keyed lookups cannot be checked; {fix} or set unanalyzable: advise or ignore"
        ),
        import: None,
        target: Some("unanalyzable".to_owned()),
    }
}

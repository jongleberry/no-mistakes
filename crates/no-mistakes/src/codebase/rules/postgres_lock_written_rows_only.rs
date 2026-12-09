use crate::codebase::postgres::EmbeddedSqlOptions;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};
mod policy;
mod scan;
pub(crate) use policy::{requires_schema_catalog, uses_migration_evidence};
use policy::{Allow, Mode, WriteSet};
pub const RULE_ID: &str = "postgres-lock-written-rows-only";
pub(crate) const SHARE_LOCK_THEN_WRITE: &str = "share-lock-then-write";
pub(crate) const REDUNDANT_PRELOCK: &str = "redundant-prelock";
const REDUNDANT_SUBQUERY: &str = "redundant-subquery-lock";
const PRIOR_VALUE: &str = "prelock-to-read-prior-value";
const GUARD_EXISTS: &str = "guard-exists-lock";
const TRIGGER_LOCK: &str = "row-lock-in-trigger-function";
use no_mistakes_postgres_rules::lock_written_rows_only::annotation::ANNOTATION_CLAIMS_LOCK;
pub(super) const CHECKS: [&str; 11] = [
    "row-lock-unwritten-relation",
    "table-lock",
    "constant-advisory-lock",
    "row-lock-outside-transaction",
    SHARE_LOCK_THEN_WRITE,
    REDUNDANT_PRELOCK,
    REDUNDANT_SUBQUERY,
    PRIOR_VALUE,
    GUARD_EXISTS,
    TRIGGER_LOCK,
    ANNOTATION_CLAIMS_LOCK,
];

pub(crate) fn is_opt_in_check(check: &str) -> bool {
    matches!(
        check,
        SHARE_LOCK_THEN_WRITE
            | REDUNDANT_PRELOCK
            | REDUNDANT_SUBQUERY
            | PRIOR_VALUE
            | GUARD_EXISTS
            | TRIGGER_LOCK
            | ANNOTATION_CLAIMS_LOCK
    )
}

impl CompiledOptions {
    fn mode(&self, check: &str) -> Mode {
        policy::check_mode(&self.checks, check)
    }
}
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(in crate::codebase::rules) struct Options {
    schema_catalog_path: String,
    sql_include: Vec<String>,
    sql_include_locked: bool,
    include: Vec<String>,
    exclude: Vec<String>,
    import_specifier: String,
    executor_names: Vec<String>,
    extra_executor_names: Option<Vec<String>>,
    exclude_executor_names: Vec<String>,
    executor_factory_names: Vec<String>,
    executor_type_names: Vec<String>,
    transaction_executor_type_names: Vec<String>,
    executor_option_properties: Vec<String>,
    executor_options: Vec<crate::codebase::postgres::embedded::ExecutorOption>,
    trusted_sql_tags: Vec<crate::codebase::postgres::TrustedSqlTag>,
    unanalyzable_sql: String,
    checks: BTreeMap<String, Mode>,
    allow: Vec<Allow>,
    write_sets: Vec<WriteSet>,
}
pub(in crate::codebase::rules) struct CompiledOptions {
    schema_catalog_path: Option<String>,
    trigger_sql: globset::GlobSet,
    paths: super::RuleGlobFilter,
    embedded: EmbeddedSqlOptions,
    unanalyzable: Mode,
    delegate_sql_gaps: bool,
    checks: BTreeMap<String, Mode>,
    allow: Vec<Allow>,
    write_sets: Vec<WriteSet>,
    allow_audit: Option<super::allow_audit::AllowAudit>,
    write_sets_audit: Option<super::allow_audit::AllowAudit>,
    incomplete_files: dashmap::DashSet<String>,
    checked_files: dashmap::DashSet<String>,
}
super::prepared_rule_entrypoints!(super::check_prepared_sql_rule);
pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
    facts: &crate::codebase::check_facts::CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    super::run_included_postgres_rule(
        super::PreparedRuleContext::new(root, config, all_files, sources, facts),
        RULE_ID,
        |rule| {
            let mut compiled = compile(&rule.try_rule_options()?)?;
            compiled.delegate_sql_gaps = rule.delegate_sql_gaps;
            let filter = super::path_filter::RulePathFilter::new(root, config, rule)?;
            compiled.schema_catalog_path = compiled
                .schema_catalog_path
                .filter(|path| facts.catalog_matches_path(path, |path| filter.is_match(path)));
            compiled.allow_audit = Some(super::allow_audit::AllowAudit::new(
                root,
                config,
                rule,
                Some(sources),
                "allow",
                compiled.allow.len(),
            ));
            compiled.write_sets_audit = Some(super::allow_audit::AllowAudit::new(
                root,
                config,
                rule,
                Some(sources),
                "writeSets",
                compiled.write_sets.len(),
            ));
            Ok(compiled)
        },
        |options, rel| options.paths.includes(rel),
        scan::scan,
    )
}
pub(in crate::codebase::rules) fn compile(options: &Options) -> Result<CompiledOptions> {
    policy::validate(options)?;
    let unanalyzable =
        match crate::codebase::postgres::unanalyzable_sql_mode(RULE_ID, &options.unanalyzable_sql)?
        {
            crate::codebase::postgres::UnanalyzableSqlMode::Fail => Mode::Fail,
            crate::codebase::postgres::UnanalyzableSqlMode::Advise => Mode::Advise,
            crate::codebase::postgres::UnanalyzableSqlMode::Ignore => Mode::Ignore,
        };
    let mut embedded =
        EmbeddedSqlOptions::configured(&options.import_specifier, &options.executor_names)
            .with_extra_executor_names(options.extra_executor_names.as_deref())
            .with_exclude_executor_names(&options.exclude_executor_names)
            .with_scoped_executors(
                &options.executor_factory_names,
                &options.executor_type_names,
            )
            .with_transaction_executor_types(&options.transaction_executor_type_names)
            .with_executor_option_properties(&options.executor_option_properties)
            .with_executor_options(&options.executor_options)
            .with_trusted_sql_tags(&options.trusted_sql_tags);
    embedded.track_transaction_helpers = true;
    embedded.track_share_lock_writes = options
        .checks
        .get(SHARE_LOCK_THEN_WRITE)
        .is_some_and(|mode| *mode != Mode::Ignore);
    embedded.track_redundant_prelocks =
        options.checks.get(REDUNDANT_PRELOCK) == Some(&Mode::Advise);
    Ok(CompiledOptions {
        schema_catalog_path: (!options.schema_catalog_path.is_empty())
            .then(|| options.schema_catalog_path.clone()),
        trigger_sql: if options
            .checks
            .get(TRIGGER_LOCK)
            .is_some_and(|mode| *mode != Mode::Ignore)
        {
            crate::codebase::postgres::compile_sql_include(
                &crate::codebase::postgres::effective_sql_include(
                    &options.sql_include,
                    options.sql_include_locked,
                ),
            )?
        } else {
            globset::GlobSet::empty()
        },
        paths: super::RuleGlobFilter::new(RULE_ID, &options.include, &options.exclude)?,
        embedded,
        incomplete_files: dashmap::DashSet::new(),
        checked_files: dashmap::DashSet::new(),
        allow_audit: None,
        write_sets_audit: None,
        unanalyzable,
        delegate_sql_gaps: false,
        checks: options.checks.clone(),
        allow: options.allow.clone(),
        write_sets: options.write_sets.clone(),
    })
}
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;

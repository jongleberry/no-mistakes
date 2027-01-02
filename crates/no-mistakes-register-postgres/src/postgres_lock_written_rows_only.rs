use crate::postgres::EmbeddedSqlOptions;
use crate::CheckFactMapPostgresExt as _;
use anyhow::Result;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};
mod policy;
mod scan;
pub(crate) use no_mistakes_core::codebase::rules::postgres_lock_written_rows_only::{
    requires_schema_catalog, uses_migration_evidence,
};
pub use no_mistakes_postgres_rules::lock_written_rows_only::RULE_ID;
pub(crate) use no_mistakes_postgres_rules::lock_written_rows_only::{
    ANNOTATION_CLAIMS_LOCK, CHECKS, GUARD_EXISTS, REDUNDANT_PRELOCK, SHARE_LOCK_THEN_WRITE,
    TRIGGER_LOCK,
};
use policy::{Allow, Mode, WriteSet};
impl CompiledOptions {
    fn mode(&self, check: &str) -> Mode {
        policy::check_mode(&self.checks, check)
    }
}
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Options {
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
    executor_options: Vec<crate::postgres::embedded::ExecutorOption>,
    trusted_sql_tags: Vec<crate::postgres::TrustedSqlTag>,
    unanalyzable_sql: String,
    checks: BTreeMap<String, Mode>,
    allow: Vec<Allow>,
    write_sets: Vec<WriteSet>,
}
pub(crate) struct CompiledOptions {
    lock_reason_markers: Vec<String>,
    lock_reason_helpers: BTreeSet<String>,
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
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
    facts: &no_mistakes_core::codebase::check_facts::CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    super::run_included_postgres_rule(
        super::PreparedRuleContext::new(root, config, all_files, sources, facts),
        RULE_ID,
        |rule| {
            let mut compiled = compile(&rule.try_rule_options()?)?;
            compiled.lock_reason_markers = configured_lock_reason_markers(config);
            compiled.lock_reason_helpers = configured_lock_reason_helpers(config);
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
pub(crate) fn compile(options: &Options) -> Result<CompiledOptions> {
    policy::validate(options)?;
    let unanalyzable =
        match crate::postgres::unanalyzable_sql_mode(RULE_ID, &options.unanalyzable_sql)? {
            crate::postgres::UnanalyzableSqlMode::Fail => Mode::Fail,
            crate::postgres::UnanalyzableSqlMode::Advise => Mode::Advise,
            crate::postgres::UnanalyzableSqlMode::Ignore => Mode::Ignore,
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
    embedded.follow_callable_transactions = true;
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
            crate::postgres::compile_sql_include(&crate::postgres::effective_sql_include(
                &options.sql_include,
                options.sql_include_locked,
            ))?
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
        lock_reason_markers: vec![
            no_mistakes_postgres_rules::lock_reason::DEFAULT_MARKER.to_string()
        ],
        lock_reason_helpers: BTreeSet::new(),
    })
}

fn configured_lock_reason_rules(
    config: &NoMistakesConfig,
) -> impl Iterator<Item = &no_mistakes_rule_kernel::config::rules::RuleDef> {
    config.rules.iter().filter(|rule| {
        rule.rule == no_mistakes_postgres_rules::lock_reason::RULE_ID
            && config.rule_has_effective_target(rule)
    })
}

fn configured_lock_reason_helpers(config: &NoMistakesConfig) -> BTreeSet<String> {
    configured_lock_reason_rules(config)
        .filter_map(|rule| rule.options.get("helpers"))
        .filter_map(|helpers| helpers.as_sequence())
        .flatten()
        .filter_map(|helper| helper.as_str().map(str::to_string))
        .collect()
}

fn configured_lock_reason_markers(config: &NoMistakesConfig) -> Vec<String> {
    let mut markers =
        BTreeSet::from([no_mistakes_postgres_rules::lock_reason::DEFAULT_MARKER.to_string()]);
    markers.extend(
        configured_lock_reason_rules(config)
            .filter_map(|rule| rule.options.string("marker").map(str::to_string)),
    );
    markers.into_iter().collect()
}
#[cfg(test)]
mod tests;

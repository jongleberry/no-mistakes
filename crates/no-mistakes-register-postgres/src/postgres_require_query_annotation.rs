use anyhow::Result;
use no_mistakes_core::codebase::postgres::EmbeddedSqlOptions;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde::Deserialize;
use std::path::{Path, PathBuf};

mod scan;

pub use no_mistakes_postgres_rules::require_query_annotation::RULE_ID;

use scan::scan_with_sources;

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Options {
    pub(crate) include: Vec<String>,
    pub(crate) exclude: Vec<String>,
    pub(crate) import_specifier: String,
    pub(crate) executor_names: Vec<String>,
    pub(crate) extra_executor_names: Option<Vec<String>>,
    pub(crate) exclude_executor_names: Vec<String>,
    pub(crate) executor_factory_names: Vec<String>,
    #[serde(default)]
    pub(crate) executor_syntax: no_mistakes_postgres_engine::options::ExecutorSyntax,
    pub(crate) executor_type_names: Vec<String>,
    pub(crate) trusted_sql_tags: Vec<no_mistakes_core::codebase::postgres::TrustedSqlTag>,
    pub(crate) sql_literal_helpers: Vec<String>,
    pub(crate) unanalyzable_sql: UnanalyzableSql,
}

#[derive(Clone, Copy, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) enum UnanalyzableSql {
    #[default]
    Report,
    Ignore,
    Advise,
}

pub(crate) struct CompiledOptions {
    paths: super::RuleGlobFilter,
    embedded: EmbeddedSqlOptions,
    unanalyzable_sql: UnanalyzableSql,
    effort: no_mistakes_core::config::v2::Effort,
}

super::prepared_rule_entrypoints!(super::check_prepared_sql_rule);

pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
    facts: &no_mistakes_core::codebase::check_facts::CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    // Both rule dispatch and applications can be stolen by Rayon. The prepared
    // source session retains the request observer even when worker TLS is empty.
    let observer = sources.observer().map(AsRef::as_ref);
    super::run_included_postgres_rule(
        super::PreparedRuleContext::new(root, config, all_files, sources, facts),
        RULE_ID,
        |rule| {
            let mut compiled = compile_options(&rule.try_rule_options()?)?;
            let policy = config.effective_rule_analysis(rule)?;
            compiled.effort = policy.effort;
            compiled.unanalyzable_sql = match policy.unanalyzable {
                no_mistakes_core::config::v2::Unanalyzable::Report
                | no_mistakes_core::config::v2::Unanalyzable::Error => UnanalyzableSql::Report,
                no_mistakes_core::config::v2::Unanalyzable::Advise => UnanalyzableSql::Advise,
                no_mistakes_core::config::v2::Unanalyzable::Ignore => UnanalyzableSql::Ignore,
            };
            Ok(compiled)
        },
        |compiled, rel| compiled.paths.includes(rel),
        |root, compiled, files, sources, facts| {
            let mut findings = scan_with_sources(root, compiled, files, sources, facts, observer)?;
            if compiled.effort != no_mistakes_core::config::v2::Effort::Low {
                scan::rust_sqlx::extend(&mut findings, root, compiled, files, facts.prepared())?;
                findings.sort();
            }
            Ok(findings)
        },
    )
}

pub(crate) fn compile_options(opts: &Options) -> Result<CompiledOptions> {
    for helper in &opts.sql_literal_helpers {
        anyhow::ensure!(
            helper.split_once('#').is_some_and(|(module, export)| {
                !module.trim().is_empty()
                    && !export.trim().is_empty()
                    && !export.contains('#')
                    && module.trim() == module
                    && export.trim() == export
            }),
            "{RULE_ID}: sqlLiteralHelpers entries must be nonempty module#export identities"
        );
    }
    Ok(CompiledOptions {
        paths: super::RuleGlobFilter::new(RULE_ID, &opts.include, &opts.exclude)?,
        unanalyzable_sql: opts.unanalyzable_sql,
        effort: no_mistakes_core::config::v2::Effort::Max,
        embedded: EmbeddedSqlOptions::configured(&opts.import_specifier, &opts.executor_names)
            .with_extra_executor_names(opts.extra_executor_names.as_deref())
            .with_exclude_executor_names(&opts.exclude_executor_names)
            .with_executor_syntax(&opts.executor_syntax)
            .with_scoped_executors(&opts.executor_factory_names, &opts.executor_type_names)
            .with_trusted_sql_tags(&opts.trusted_sql_tags)
            .with_sql_literal_helpers(&opts.sql_literal_helpers),
    })
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod verdict_tests;

#[cfg(test)]
mod loop_carried_tests;
#[cfg(test)]
mod loop_path_tests;

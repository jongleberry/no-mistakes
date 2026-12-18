use crate::codebase::check_facts::SqlFactContext;
use crate::codebase::ts_source::relative_slash_path;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub(super) mod manifest;

#[doc(hidden)]
pub fn needs_manifest_imports(config: &NoMistakesConfig) -> bool {
    manifest_rules(config).next().is_some()
}

fn manifest_rules(config: &NoMistakesConfig) -> impl Iterator<Item = &crate::config::v2::schema::RuleDef> {
    config.rule_applications(RULE_ID).into_iter().filter(|rule| {
        rule.options.get("planEvidence").and_then(|plan| plan.get("scenarioManifests")).is_some()
    })
}

#[doc(hidden)]
pub fn manifest_project_roots(root: &Path, config: &NoMistakesConfig) -> Vec<PathBuf> {
    let mut roots: Vec<_> = manifest_rules(config)
        .filter(|rule| !rule.include.is_empty())
        .flat_map(|rule| super::target_roots(root, config, rule))
        .map(|path| crate::codebase::ts_resolver::normalize_path(&path))
        .collect();
    roots.sort();
    roots.dedup();
    roots
}

mod scan;
pub(crate) use no_mistakes_postgres_rules::sql_statement_policy::Options;
pub use no_mistakes_postgres_rules::sql_statement_policy::RULE_ID;
use no_mistakes_postgres_rules::sql_statement_policy::{
    compile_with_scope, CompiledOptions as Policy,
};

pub(in crate::codebase::rules) struct CompiledOptions {
    paths: super::RuleGlobFilter,
    policy: Policy,
}

pub(crate) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let sources = super::source_store_for_files(all_files);
    check_with_files_and_sources(root, config, all_files, &sources)
}

pub(crate) fn check_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &std::sync::Arc<crate::codebase::ts_source::SourceStore>,
) -> Result<Vec<RuleFinding>> {
    if needs_manifest_imports(config) {
        return super::nextjs_redirect_destinations::with_standalone_resolver(
            root, config, all_files, sources, |resolver| {
                prepare_and_check(root, config, all_files, sources, resolver.imports().as_ref())
            },
        );
    }
    prepare_and_check(root, config, all_files, sources, None)
}

pub(super) fn prepare_and_check(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &std::sync::Arc<crate::codebase::ts_source::SourceStore>,
    scope: manifest::Scope<'_>,
) -> Result<Vec<RuleFinding>> {
    let facts = crate::codebase::postgres::prepare_rule_sql_facts(
        root,
        all_files,
        std::sync::Arc::clone(sources),
        config,
        &[RULE_ID],
    )?;
    let mut findings =
        check_in_scope(root, config, all_files, sources, &facts, scope)?;
    findings.extend(
        super::postgres_unanalyzable_schema::diagnostics_for_rule(
            root, config, all_files, &facts, RULE_ID,
        )?
        .findings,
    );
    super::sort_findings(&mut findings);
    Ok(findings)
}

pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
    facts: &crate::codebase::check_facts::CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    check_in_scope(root, config, all_files, sources, facts, None)
}

pub(super) fn check_in_scope(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
    facts: &crate::codebase::check_facts::CheckFactMap,
    scope: manifest::Scope<'_>,
) -> Result<Vec<RuleFinding>> {
    let mut findings = super::PostgresFindings::default();
    for (index, rule) in config.rule_applications(RULE_ID).into_iter().enumerate() {
        let opts: Options = rule.try_rule_options()?;
        let compiled = compile_options(&opts)?;
        let target_roots = super::target_roots(root, config, rule);
        let skip = super::skip_dir_set(config);
        let files: Vec<PathBuf> = all_files
            .iter()
            .filter(|path| super::file_allowed_by_roots_and_skip(root, &skip, path, &target_roots))
            .cloned()
            .collect();
        let mut files = super::path_filter::filter_rule_files(root, config, rule, &files)?;
        files.retain(|path| compiled.paths.includes(&sql_rel(root, path)));
        let view = facts.for_sql_application(index, rule.name.as_deref());
        findings.extend(scan::scan(
            root,
            &compiled,
            &files,
            sources,
            scope,
            view.as_ref()
                .map_or(facts as &dyn SqlFactContext, |view| view),
        )?);
    }
    Ok(findings.finish())
}

pub(in crate::codebase::rules) fn compile_options(opts: &Options) -> Result<CompiledOptions> {
    let (paths, policy) = compile_with_scope(opts, || {
        super::RuleGlobFilter::new(RULE_ID, &opts.include, &opts.exclude)
    })?;
    Ok(CompiledOptions { paths, policy })
}

fn sql_rel(root: &Path, path: &Path) -> String {
    relative_slash_path(root, path)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod expanded_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod context_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod parse_failure_tests;

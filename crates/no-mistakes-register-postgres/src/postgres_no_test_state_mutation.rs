//! Prevent persistent database mutations in explicitly selected test code.
mod scan;

use super::path_filter::GlobMatcher;
use anyhow::Result;
use no_mistakes_core::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_postgres_rules::no_test_state_mutation as evaluator;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(crate) use evaluator::Options;
pub use evaluator::RULE_ID;

pub(crate) struct CompiledOptions {
    tests: GlobMatcher,
    helpers: GlobMatcher,
    policy: evaluator::CompiledOptions,
}

impl CompiledOptions {
    pub(crate) fn new(options: &Options) -> Result<Self> {
        let ((tests, helpers), policy) = evaluator::compile_with_scope(options, || {
            let tests = GlobMatcher::new(&options.test_globs, &format!("{RULE_ID} testGlobs"))?;
            let helpers =
                GlobMatcher::new(&options.helper_roots, &format!("{RULE_ID} helperRoots"))?;
            Ok((tests, helpers))
        })?;
        Ok(Self {
            tests,
            helpers,
            policy,
        })
    }

    fn includes(&self, root: &Path, path: &Path, allow_rust: bool) -> bool {
        let rel = relative_slash_path(root, path);
        self.includes_relative(path, &rel, allow_rust)
    }

    pub(crate) fn includes_relative(&self, path: &Path, rel: &str, allow_rust: bool) -> bool {
        (no_mistakes_core::codebase::dependencies::extract::is_indexable(path)
            || (allow_rust
                && no_mistakes_core::codebase::postgres::prepared::rust_sql::supports(
                    path,
                    &self.policy.embedded,
                )))
            && (self.tests.is_match(rel) || self.helpers.is_match(rel))
    }
}

pub fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let sources = super::source_store_for_files(files);
    check_with_files_and_sources(root, config, files, &sources)
}

pub(crate) fn check_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &Arc<SourceStore>,
) -> Result<Vec<RuleFinding>> {
    let prepared_config =
        no_mistakes_core::codebase::rule_analysis_hooks::prepare_requested_rule_config(
            root, RULE_ID, config, files, sources,
        )?;
    let config = prepared_config.as_ref().unwrap_or(config);
    let facts = no_mistakes_core::codebase::postgres::prepare_rule_sql_facts(
        root,
        files,
        Arc::clone(sources),
        config,
        &[RULE_ID],
    )?;
    check_with_files_sources_and_facts(root, config, files, sources, &facts)
}

pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    facts: &no_mistakes_core::codebase::check_facts::CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    let mut findings = super::PostgresFindings::default();
    for (index, rule) in config.rule_applications(RULE_ID).into_iter().enumerate() {
        let options: Options = rule.try_rule_options()?;
        let compiled = CompiledOptions::new(&options)?;
        let allow_rust = config.effective_rule_analysis(rule)?.effort
            != no_mistakes_core::config::v2::Effort::Low;
        let files = super::selected_rule_files(root, config, rule, all_files)?;
        let files: Vec<_> = files
            .into_iter()
            .filter(|path| compiled.includes(root, path, allow_rust))
            .collect();
        let mut view = facts.for_sql_application_with_advice(index, rule.name.as_deref());
        if config.effective_rule_analysis(rule)?.effort == no_mistakes_core::config::v2::Effort::Low
        {
            view = view.with_low_sql(RULE_ID);
        }
        findings.extend(scan::scan(root, &compiled, &files, sources, &view)?);
    }
    Ok(findings.finish())
}

#[cfg(test)]
mod tests;

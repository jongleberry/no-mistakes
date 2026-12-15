use crate::codebase::dependencies::extract::is_indexable;
use crate::config::v2::schema::NoMistakesConfig;
use anyhow::{bail, Result};
pub use no_mistakes_playwright::nextjs_no_caching::{
    extract, extract_program, finish_visitor, low, prepare_visitor, rendering,
    NextjsCachingFinding, NextjsCachingVisitor, RULE_ID,
};
use no_mistakes_rule_kernel::finding::RuleFinding;

use std::path::{Path, PathBuf};

pub(crate) mod effort;
pub use effort::configure_effort_plan;

#[cfg(not(test))]
macro_rules! record_aggregate_scope_check {
    () => {};
}

#[cfg(test)]
#[macro_use]
mod tests;

mod inputs;
pub(crate) use inputs::SourceInputs;

pub fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    super::check_indexed_standalone(root, config, check_files)
}

pub(crate) fn diagnostics_with_facts_for_aggregate(
    root: &Path,
    config: &NoMistakesConfig,
    shared: &crate::codebase::check_facts::CheckFactMap,
    inferred_roots: Option<&crate::codebase::config::InferredRoots>,
    defer_suppression: bool,
) -> Result<no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics> {
    let root = crate::codebase::ts_resolver::normalize_path(root);
    let mut diagnostics = no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics::default();
    let mut inferred_roots = inferred_roots.cloned().unwrap_or_default();
    for rule in config.rule_applications(RULE_ID) {
        let policy = config.effective_rule_analysis(rule)?;
        let low = policy.effort == crate::config::v2::Effort::Low;
        let inputs = SourceInputs::new(&root, config, rule, &mut inferred_roots)?;
        for path in shared.files() {
            if !is_indexable(path) {
                continue;
            }
            let Some(facts) = shared.ts.get(path) else {
                continue;
            };
            let selected = if low {
                &facts.nextjs_caching_low
            } else {
                &facts.nextjs_caching
            };
            // Complete empty facts cannot produce findings or advisories. Keep
            // incomplete facts on the ordered scope/error path below.
            if facts.source.is_some() && selected.as_ref().is_some_and(Vec::is_empty) {
                continue;
            }
            if !inputs.contains(path) {
                continue;
            }
            if facts.parse_error.is_some() {
                continue;
            }
            let Some(source) = facts.source.as_ref() else {
                bail!("{} requires source facts for {}", RULE_ID, path.display());
            };
            let Some(cache_facts) = selected.as_ref() else {
                bail!(
                    "{} requires Next.js caching facts for {}",
                    RULE_ID,
                    path.display()
                );
            };
            rendering::append_diagnostics(
                &mut diagnostics,
                &root,
                path,
                source,
                cache_facts,
                policy,
                defer_suppression,
            );
        }
    }
    super::sort_findings(&mut diagnostics.findings);
    super::sort_findings(&mut diagnostics.advisories);
    Ok(diagnostics)
}

fn check_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let mut findings = Vec::new();
    let mut inferred_roots = crate::codebase::config::InferredRoots::default();
    for rule in config.rule_applications(RULE_ID) {
        let policy = config.effective_rule_analysis(rule)?;
        let target_roots =
            super::target_roots_with_inferred(root, config, rule, &mut inferred_roots);
        let filter = super::path_filter::RulePathFilter::new_with_inferred(
            root,
            config,
            rule,
            &mut inferred_roots,
        );
        let filter = filter?;
        findings.extend(no_mistakes_playwright::nextjs_no_caching::evaluate_files(
            root,
            files,
            &target_roots,
            |path| filter.is_match(path),
            policy,
        ));
    }
    super::sort_findings(&mut findings);
    Ok(findings)
}

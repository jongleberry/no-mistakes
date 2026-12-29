use anyhow::Result;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::config::InferredRoots;
use no_mistakes_core::codebase::dependencies::extract::is_indexable;
use no_mistakes_core::codebase::rules::nextjs_no_caching::SourceInputs;
use no_mistakes_core::codebase::rules::path_filter::RulePathFilter;
use no_mistakes_core::codebase::rules::{sort_findings, target_roots_with_inferred};
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::config::v2::schema::NoMistakesConfig;
use no_mistakes_playwright::nextjs_no_caching::prepared::CachingFacts;
pub use no_mistakes_playwright::nextjs_no_caching::{
    extract, extract_program, finish_visitor, low, prepare_visitor, rendering,
    NextjsCachingFinding, NextjsCachingVisitor, RULE_ID,
};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

#[cfg(test)]
fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    crate::ensure_installed();
    no_mistakes_core::codebase::rules::nextjs_no_caching::check(root, config)
}

pub fn diagnostics_with_facts_for_aggregate(
    root: &Path,
    config: &NoMistakesConfig,
    shared: &CheckFactMap,
    inferred_roots: Option<&InferredRoots>,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let root = normalize_path(root);
    let mut diagnostics = AnalysisDiagnostics::default();
    let mut inferred_roots = inferred_roots.cloned().unwrap_or_default();
    for rule in config.rule_applications(RULE_ID) {
        let policy = config.effective_rule_analysis(rule)?;
        let inputs = SourceInputs::new(&root, config, rule, &mut inferred_roots)?;
        for path in shared.files() {
            if !is_indexable(path) {
                continue;
            }
            let Some(facts) = shared.ts.get(path) else {
                continue;
            };
            CachingFacts {
                source: facts.source.as_deref(),
                parse_error: facts.parse_error.is_some(),
                low: facts.nextjs_caching_low.as_deref(),
                max: facts.nextjs_caching.as_deref(),
            }
            .append(
                &mut diagnostics,
                &root,
                path,
                || inputs.contains(path),
                policy,
                defer_suppression,
            )?;
        }
    }
    sort_findings(&mut diagnostics.findings);
    sort_findings(&mut diagnostics.advisories);
    Ok(diagnostics)
}

pub fn check_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let mut findings = Vec::new();
    let mut inferred_roots = InferredRoots::default();
    for rule in config.rule_applications(RULE_ID) {
        let policy = config.effective_rule_analysis(rule)?;
        let target_roots = target_roots_with_inferred(root, config, rule, &mut inferred_roots);
        let filter = RulePathFilter::new_with_inferred(root, config, rule, &mut inferred_roots)?;
        findings.extend(no_mistakes_playwright::nextjs_no_caching::evaluate_files(
            root,
            files,
            &target_roots,
            |path| filter.is_match(path),
            policy,
        ));
    }
    sort_findings(&mut findings);
    Ok(findings)
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod effort_tests;

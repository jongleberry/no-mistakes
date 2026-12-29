use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::rules::changed_lines::{ChangedLines, ChangedLinesSpec};
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_testing_engine::coverage_patch::{Aggregate, CoveragePatchRuleOptions};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub use no_mistakes_testing_engine::ids::COVERAGE_PATCH as RULE_ID;

mod allowances;
mod demands;
pub(super) use demands::add_demands;
mod scope;
pub(super) use scope::PatchScope;

pub fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    super::quality_metrics::diagnostics_with_files(root, config, files, diagnostics_prepared)
        .map(|output| output.findings)
}

#[doc(hidden)]
pub fn diagnostics_prepared(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    facts: Option<&crate::codebase::check_facts::CheckFactMap>,
    sources: &SourceStore,
    session: Option<&AnalysisSession>,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let root = normalize_path(root);
    // Assign paths in configuration order before evaluating independent pools in parallel.
    let mut scope = PatchScope::new(files);
    let mut applications = Vec::new();
    let rules = config.rule_applications(RULE_ID);
    let multiple = rules.len() > 1;
    for (index, rule) in rules.into_iter().enumerate() {
        applications.push((
            rule.name
                .clone()
                .or_else(|| multiple.then(|| (index + 1).to_string())),
            rule,
            scope.take(&root, config, rule)?,
        ));
    }
    super::file_diagnostics::collect_prepared_applications(
        RULE_ID,
        &root,
        applications,
        sources,
        session,
        defer_suppression,
        |app| run_application(&root, config, facts, sources, session, app),
    )
}

pub(super) fn changed_lines_for_paths(
    root: &Path,
    spec: ChangedLinesSpec<'_>,
    paths: &[PathBuf],
    session: Option<&AnalysisSession>,
) -> Result<Arc<BTreeMap<String, ChangedLines>>> {
    let root = normalize_path(root);
    super::changed_lines::changed_lines_cached(session, &root, spec, paths, RULE_ID)
}

fn run_application(
    root: &Path,
    config: &NoMistakesConfig,
    facts: Option<&crate::codebase::check_facts::CheckFactMap>,
    sources: &SourceStore,
    session: Option<&AnalysisSession>,
    (entry, rule, paths): (Option<String>, &RuleDef, Vec<PathBuf>),
) -> Result<AnalysisDiagnostics> {
    let options = rule
        .strict_rule_options::<CoveragePatchRuleOptions>()?
        .validate()?;
    let spec = ChangedLinesSpec {
        base: &options.base,
        head: options.head.as_deref(),
        ignore_whitespace_eol: options.ignore_whitespace_eol,
    };
    let changed = super::changed_lines::changed_lines_cached(session, root, spec, &paths, RULE_ID)?;
    let adds_lines = changed.values().any(|lines| !lines.added.is_empty());
    let allowances =
        allowances::Allowances::read(root, config, rule, &options, sources, session, adds_lines)?;
    let baseline = allowances.index()?;
    let hooks = &super::rule_set::testing().coverage_patch;
    let mut output = AnalysisDiagnostics::default();
    if !adds_lines {
        if options.require_records && !paths.is_empty() {
            (hooks.require_records)(root, &options, sources)?;
        } else if !options.lcov_providers.is_empty() {
            no_mistakes_rule_kernel::lcov_providers::validate_configured(
                root,
                RULE_ID,
                &options.lcov_providers,
                &options.lcov_files,
            )?;
        }
        // A change that only deletes files leaves their rows behind.
        output.findings = allowances.findings(|_| false);
        return Ok(output);
    }
    let policy = config.effective_rule_analysis(rule)?.unanalyzable;
    let changed_added = changed
        .iter()
        .map(|(file, lines)| (file.clone(), &lines.added))
        .collect();
    let evaluated = (hooks.evaluate)(super::rule_set::CoveragePatchEvalRequest {
        root,
        facts,
        options: &options,
        entry: entry.as_deref(),
        message: rule.message.as_deref(),
        policy,
        baseline: &baseline,
        changed_added: &changed_added,
        sources,
    })?;
    for file in &evaluated.used_allowance_files {
        allowances.mark_used(file);
    }
    output.findings.extend(evaluated.findings);
    output.advisories.extend(evaluated.advisories);
    // Diff aggregation judges the pool as a whole, so one changed executable
    // file missing from LCOV makes every staleness judgment inconclusive.
    // File aggregation stays file-local: only entries in unproven files defer.
    let pool_unproven =
        matches!(options.aggregate, Aggregate::Diff) && !evaluated.unproven_files.is_empty();
    output.findings.extend(allowances.findings(|file| {
        !evaluated.coverage_incomplete
            && !pool_unproven
            && changed
                .get(file)
                .is_some_and(|lines| !lines.added.is_empty())
            && !evaluated.unproven_files.contains(file)
    }));
    Ok(output)
}

#[cfg(all(test, unix))]
mod tests;

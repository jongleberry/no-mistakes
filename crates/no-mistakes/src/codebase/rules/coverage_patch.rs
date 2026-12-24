use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::rules::changed_lines::{ChangedLines, ChangedLinesSpec};
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::baseline::{read_baseline_file, BaselineIndex};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_quality::coverage_patch::{CoveragePatchRuleOptions, PatchCoverage};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub use no_mistakes_rules_quality::coverage_patch::RULE_ID;

mod demands;
mod measure_files;
mod reconcile;
pub(super) use demands::add_demands;
mod scope;
use no_mistakes_rules_testing::coverage_patch::lcov_files;
pub(super) use scope::PatchScope;

pub fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    diagnostics_prepared(
        root,
        config,
        files,
        &super::source_store_for_files(files),
        None,
        false,
    )
    .map(|output| output.findings)
}

#[doc(hidden)]
pub fn diagnostics_prepared(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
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
        |app| run_application(&root, config, sources, session, app),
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
    sources: &SourceStore,
    session: Option<&AnalysisSession>,
    (entry, rule, paths): (Option<String>, &RuleDef, Vec<PathBuf>),
) -> Result<AnalysisDiagnostics> {
    let options = rule
        .strict_rule_options::<CoveragePatchRuleOptions>()?
        .validate()?;
    let audit = super::allow_audit::AllowAudit::new_files(
        root,
        config,
        rule,
        Some(sources),
        "exceptions",
        options.exceptions.len(),
    );
    let inline_exceptions = options
        .exceptions
        .iter()
        .enumerate()
        .map(|(index, entry)| ((entry.file.clone(), entry.symbol.clone()), index))
        .collect::<BTreeMap<_, _>>();
    let spec = ChangedLinesSpec {
        base: &options.base,
        head: options.head.as_deref(),
        ignore_whitespace_eol: options.ignore_whitespace_eol,
    };
    let changed = super::changed_lines::changed_lines_cached(session, root, spec, &paths, RULE_ID)?;
    let mut output = AnalysisDiagnostics::default();
    if !changed.values().any(|lines| !lines.added.is_empty()) {
        if options.require_records && !paths.is_empty() {
            let resolved =
                lcov_files::resolve_lcov_files(root, &root.canonicalize()?, &options.lcov_files)?;
            measure_files::require_records(&resolved, sources)?;
        }
        return Ok(output);
    }
    let baseline = options
        .baseline_file
        .as_deref()
        .map(|file| read_baseline_file(root, RULE_ID, file, sources))
        .transpose()?;
    let baseline = BaselineIndex::build(RULE_ID, baseline.as_ref(), &options.exceptions)?;
    let policy = config.effective_rule_analysis(rule)?.unanalyzable;
    let mut coverage = PatchCoverage::with_strip_prefixes(
        &no_mistakes_invocation::RepoPath::slash_os_display(root),
        &options.strip_prefixes,
    );
    let canonical_root = root.canonicalize()?;
    let resolved_lcovs =
        lcov_files::resolve_lcov_files(root, &canonical_root, &options.lcov_files)?;
    if options.require_records {
        measure_files::require_records(&resolved_lcovs, sources)?;
    }
    let coverage_incomplete = measure_files::load_lcovs(
        policy,
        &mut coverage,
        &resolved_lcovs,
        sources,
        &mut output,
    )?;
    let measured = measure_files::measure_changed(
        root,
        policy,
        &coverage,
        &baseline,
        &changed,
        sources,
        &mut output,
    );
    let unproven_files = &measured.unproven_files;
    let measured = measured.counts;
    let (evaluated, allowance_used) =
        options.evaluate(&measured, entry.as_deref(), rule.message.as_deref());
    for (counts, used) in measured.iter().zip(&allowance_used) {
        if *used {
            if let Some(index) = inline_exceptions.get(&(
                counts.file().to_string(),
                no_mistakes_rules_quality::coverage_patch::TARGET.to_string(),
            )) {
                audit.usage.mark(*index);
            }
        }
    }
    output.findings.extend(evaluated);
    // Diff aggregation judges the pool as a whole, so one changed executable
    // file missing from LCOV makes every staleness judgment inconclusive.
    // File aggregation stays file-local: only entries in unproven files defer.
    let pool_unproven = matches!(
        options.aggregate,
        no_mistakes_rules_quality::coverage_patch::Aggregate::Diff
    ) && !unproven_files.is_empty();
    output.findings.extend(audit.finish(
        |index| {
            let entry = &options.exceptions[index];
            audit.lacks_file(&entry.file)
                || !coverage_incomplete
                    && !pool_unproven
                    && changed
                        .get(&entry.file)
                        .is_some_and(|lines| !lines.added.is_empty())
                    && !unproven_files.contains(&entry.file)
        },
        |index| {
            let entry = &options.exceptions[index];
            format!("{}#{}", entry.file, entry.symbol)
        },
    ));
    Ok(output)
}

#[cfg(all(test, unix))]
mod tests;

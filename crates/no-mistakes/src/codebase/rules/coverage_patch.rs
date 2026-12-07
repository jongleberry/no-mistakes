use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::rules::changed_lines::{ChangedLines, ChangedLinesSpec};
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::{Context, Result};
use no_mistakes_rule_kernel::baseline::{read_baseline_file, BaselineIndex};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::suppression::SuppressionIndex;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_quality::coverage_patch::{
    CoveragePatchRuleOptions, PatchCoverage, PatchEvaluationContext,
};
use rayon::prelude::*;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub use no_mistakes_rules_quality::coverage_patch::RULE_ID;

mod executable;
mod lcov_files;
mod v8_reconcile;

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
    super::file_diagnostics::collect_prepared_applications(
        RULE_ID,
        &root,
        config.rule_applications(RULE_ID),
        sources,
        session,
        defer_suppression,
        |rule| run_application(&root, config, files, sources, session, rule),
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
    files: &[PathBuf],
    sources: &SourceStore,
    session: Option<&AnalysisSession>,
    rule: &RuleDef,
) -> Result<AnalysisDiagnostics> {
    let options = rule
        .strict_rule_options::<CoveragePatchRuleOptions>()?
        .validate()?;
    let paths = super::path_filter::filter_rule_files(root, config, rule, files)?;
    let spec = ChangedLinesSpec {
        base: &options.base,
        head: options.head.as_deref(),
        ignore_whitespace_eol: options.ignore_whitespace_eol,
    };
    let changed =
        super::changed_lines::changed_lines_cached(session, root, spec, &paths, RULE_ID)?;
    let mut output = AnalysisDiagnostics::default();
    if !changed.values().any(|lines| !lines.added.is_empty()) {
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
    let resolved_lcovs = lcov_files::resolve_lcov_files(root, &canonical_root, &options.lcov_files)?;
    let loaded_lcovs: Vec<Result<(&str, Arc<str>)>> = resolved_lcovs
        .par_iter()
        .map(|(file, path)| {
            let input = sources
                .read_path(path)
                .with_context(|| format!("{RULE_ID}: read {file}"))?;
            Ok((file.as_str(), input))
        })
        .collect();
    for loaded in loaded_lcovs {
        let (file, input) = loaded?;
        for diagnostic in coverage.add_lcov(input.as_bytes()) {
            output.unanalyzable(
                policy,
                unavailable(
                    file,
                    diagnostic.line,
                    &format!("invalid LCOV report: {}", diagnostic.message),
                ),
            );
        }
    }
    for (file, lines) in changed.iter() {
        let Some(&first) = lines.added.first() else {
            continue;
        };
        let index = sources.suppressions_for_path(&crate::config::resolve(root, Path::new(file)));
        let excused = |line: u32| {
            index
                .as_ref()
                .is_some_and(|index| index.matching(RULE_ID, Some(line), true).is_some())
        };
        let reconciled =
            v8_reconcile::reconciled_lines(root, file, &lines.added, &coverage, sources);
        match coverage.evaluate_with_reconciled(
            PatchEvaluationContext {
                file,
                added: &lines.added,
                min: options.min,
                baseline: &baseline,
                message: rule.message.as_deref(),
                reconciled: &reconciled,
            },
            excused,
        ) {
            Some(findings) => output.findings.extend(findings),
            None => {
                if let Some(line) = executable::first_executable_changed_line(
                    root,
                    file,
                    &lines.added,
                    first,
                    sources,
                ) {
                    output.unanalyzable(
                        policy,
                        unavailable(
                            file,
                            line as usize,
                            "no LCOV record for this changed file; include it in the coverage run",
                        ),
                    );
                }
            }
        }
    }
    Ok(output)
}

fn unavailable(file: &str, line: usize, message: &str) -> RuleFinding {
    RuleFinding {
        rule: RULE_ID.to_owned(),
        file: file.to_owned(),
        line,
        message: message.to_owned(),
        import: None,
        target: Some("unanalyzable".to_owned()),
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
    }
}

#[cfg(all(test, unix))]
mod tests;

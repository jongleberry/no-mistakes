use crate::codebase::rules::changed_lines::ChangedLines;
use crate::codebase::ts_source::SourceStore;
use no_mistakes_rule_kernel::baseline::BaselineIndex;
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, Unanalyzable};
use no_mistakes_rules_quality::coverage_patch::{FileCoverage, PatchCoverage};
use no_mistakes_rules_testing::coverage_patch::{executable, measure, unavailable};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::reconcile;

pub(super) struct Measured<'a> {
    pub(super) counts: Vec<FileCoverage<'a>>,
    pub(super) unproven_files: BTreeSet<String>,
}

pub(super) fn measure_changed<'a>(
    root: &Path,
    policy: Unanalyzable,
    coverage: &PatchCoverage,
    baseline: &BaselineIndex,
    changed: &'a BTreeMap<String, ChangedLines>,
    sources: &SourceStore,
    output: &mut AnalysisDiagnostics,
) -> Measured<'a> {
    let mut measured = Vec::new();
    let mut unproven_files = BTreeSet::new();
    for (file, lines) in changed {
        let Some(&first) = lines.added.first() else {
            continue;
        };
        let index = sources.suppressions_for_path(&crate::config::resolve(root, Path::new(file)));
        let excused = |line: u32| {
            index
                .as_ref()
                .is_some_and(|index| index.matching(super::RULE_ID, Some(line), true).is_some())
        };
        let reconciled = reconcile::reconciled_lines(root, file, &lines.added, coverage, sources);
        match measure(
            coverage,
            file,
            &lines.added,
            &reconciled,
            baseline,
            excused,
        ) {
            Some(counts) => measured.push(counts),
            None => {
                if let Some(line) = executable::first_executable_changed_line(
                    root,
                    file,
                    &lines.added,
                    first,
                    sources,
                ) {
                    unproven_files.insert(file.clone());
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
    Measured {
        counts: measured,
        unproven_files,
    }
}

/// Fail an entry whose reports together hold no `SF:` record, whatever the
/// diff: a broken coverage producer must not pass until covered code changes.
pub(super) fn require_records(
    resolved_lcovs: &[(String, std::path::PathBuf)],
    sources: &SourceStore,
) -> anyhow::Result<()> {
    use anyhow::Context;

    for (file, path) in resolved_lcovs {
        let input = sources
            .read_path(path)
            .with_context(|| format!("{}: read {file}", super::RULE_ID))?;
        if input.lines().any(|line| line.starts_with("SF:")) {
            return Ok(());
        }
    }
    let names: Vec<&str> = resolved_lcovs.iter().map(|(file, _)| file.as_str()).collect();
    anyhow::bail!(
        "{}: no SF: records in LCOV report(s) {}; check that the coverage run succeeded and wrote its results there",
        super::RULE_ID,
        names.join(", ")
    )
}

/// Load every configured LCOV file through the shared source store and feed
/// it to the coverage accumulator, reporting invalid reports through the
/// unanalyzable policy. Returns true when any report was incomplete.
pub(super) fn load_lcovs(
    policy: Unanalyzable,
    coverage: &mut PatchCoverage,
    resolved_lcovs: &[(String, std::path::PathBuf)],
    sources: &SourceStore,
    output: &mut AnalysisDiagnostics,
) -> anyhow::Result<bool> {
    use anyhow::Context;
    use rayon::prelude::*;
    use std::sync::Arc;

    let mut incomplete = false;
    let loaded: Vec<anyhow::Result<(&str, Arc<str>)>> = resolved_lcovs
        .par_iter()
        .map(|(file, path)| {
            let input = sources
                .read_path(path)
                .with_context(|| format!("{}: read {file}", super::RULE_ID))?;
            Ok((file.as_str(), input))
        })
        .collect();
    for entry in loaded {
        let (file, input) = entry?;
        for diagnostic in coverage.add_lcov(input.as_bytes()) {
            incomplete = true;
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
    Ok(incomplete)
}

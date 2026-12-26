use super::{CiImpactReport, Format};
use crate::codebase::ci_graph::model::CiWarning;
use crate::codebase::ci_graph::{analyze_impact, relative_slash, WorkflowSet};
use crate::codebase::missing_paths::{unknown_paths, UNKNOWN_CHANGED_FILE};
use crate::codebase::ts_resolver::normalize_path;
use anyhow::Result;
use std::path::{Path, PathBuf};

/// The impact of `files`, with a warning for each file that is neither on disk
/// nor known to Git, so a typo does not read as "no workflow runs".
pub(super) fn impact_with_warnings(
    root: &Path,
    set: &WorkflowSet,
    files: &[PathBuf],
) -> Result<CiImpactReport> {
    let files: Vec<PathBuf> = files
        .iter()
        .map(|file| normalize_path(&crate::config::resolve(root, file)))
        .collect();
    let changed: Vec<String> = files
        .iter()
        .map(|file| relative_slash(root, file))
        .collect();
    let mut report = analyze_impact(set, &changed);
    let unknown = unknown_paths(root, files.iter().cloned(), None)?;
    for (file, path) in files.iter().zip(changed) {
        let warning = CiWarning {
            path,
            message: UNKNOWN_CHANGED_FILE.into(),
        };
        if unknown.contains(file) && !report.warnings.contains(&warning) {
            report.warnings.push(warning);
        }
    }
    Ok(report)
}

/// The paths format has no place for these warnings.
pub(super) fn print_for_paths(report: &CiImpactReport, format: Format) {
    if !matches!(format, Format::Paths) {
        return;
    }
    for warning in &report.warnings {
        if warning.message == UNKNOWN_CHANGED_FILE {
            eprintln!("warning: {}: {}", warning.path, warning.message);
        }
    }
}

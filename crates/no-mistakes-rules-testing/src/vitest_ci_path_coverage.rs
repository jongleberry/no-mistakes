pub mod coverage_paths;
mod findings;
pub mod globs;
mod uncovered;
pub mod workflow_filters;

use anyhow::Result;
use coverage_paths::coverage_paths;
use globs::selected_by_paths_filter;
use no_mistakes_rule_kernel::finding::{sort_by_file_and_message, RuleFinding};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use uncovered::Uncovered;
pub use workflow_filters::{ci_filters_from_parsed_with_sources, CiFilter, WorkflowSelector};

pub use no_mistakes_testing_engine::ids::VITEST_CI_PATH_COVERAGE as RULE_ID;
pub use no_mistakes_testing_engine::vitest_ci_path_coverage::{
    CoverageSource, CoverageUnit, Options,
};

#[derive(Debug, Default)]
pub struct UnitDiagnostics {
    pub findings: Vec<RuleFinding>,
    pub unanalyzable: Vec<RuleFinding>,
}

/// `unfiltered` is where to report an unmapped project when no workflow has a
/// path filter to name.
pub fn evaluate_units(
    root: &Path,
    opts: &Options,
    files: &[PathBuf],
    all_files: &[PathBuf],
    filters: &[CiFilter],
    unfiltered: (&str, usize),
    units: &[CoverageUnit],
) -> Result<UnitDiagnostics> {
    let by_name = filters.iter().fold(
        BTreeMap::<&str, Vec<&CiFilter>>::new(),
        |mut map, filter| {
            map.entry(&filter.name).or_default().push(filter);
            map
        },
    );
    let (missing_file, missing_line) = filters
        .first()
        .map_or(unfiltered, |filter| (filter.workflow.as_str(), 1));
    let mut findings = Vec::new();
    let mut unknown = Vec::new();
    let mut uncovered = Uncovered::default();
    for unit in units {
        let (paths, unproven) = coverage_paths(
            root,
            unit,
            if unit.source.uses_all_files() {
                all_files
            } else {
                files
            },
        )?;
        for pattern in unproven {
            unknown.push(RuleFinding {
                file: missing_file.to_owned(),
                line: missing_line,
                rule: RULE_ID.to_owned(),
                message: format!("Cannot determine nested CI coverage for Vitest project `{}` include `{pattern}`: no selected witness path", unit.project),
                target: Some(pattern),
                import: None,
                causes: Vec::new(),
                uncovered_lines: Vec::new(),
            });
        }
        let matched = mapped_filters(opts, &unit.project, &by_name);
        if matched.is_empty() {
            if !paths.is_empty() {
                findings.push(missing_mapping_finding(missing_file, missing_line, unit));
            }
            continue;
        }
        for path in paths {
            if !matched.iter().any(|filter| {
                filter.workflow_allows(&path.rel)
                    && selected_by_paths_filter(&filter.compiled, filter.quantifier, &path.rel)
            }) {
                uncovered.report(&matched, unit, path);
            }
        }
    }
    let (path_findings, mut unanalyzable) = uncovered.into_parts();
    findings.extend(path_findings);
    unanalyzable.extend(unknown);
    sort_by_file_and_message(&mut findings);
    sort_by_file_and_message(&mut unanalyzable);
    Ok(UnitDiagnostics {
        findings,
        unanalyzable,
    })
}

fn mapped_filters<'a>(
    opts: &Options,
    project: &str,
    by_name: &'a BTreeMap<&str, Vec<&'a CiFilter>>,
) -> Vec<&'a CiFilter> {
    mapped_filter_names(opts, project)
        .iter()
        .flat_map(|name| by_name.get(name.as_str()).into_iter().flatten().copied())
        .collect()
}

pub fn mapped_filter_names(opts: &Options, project: &str) -> Vec<String> {
    opts.project_filters
        .get(project)
        .filter(|names| !names.is_empty())
        .cloned()
        .unwrap_or_else(|| vec![project.to_string()])
}

pub fn missing_mapping_finding(file: &str, line: usize, unit: &CoverageUnit) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        rule: RULE_ID.to_string(),
        file: file.to_string(),
        line,
        message: format!(
            "Vitest project `{}` {} paths are not mapped to any CI path filter; configure options.projectFilters.{}",
            unit.project,
            unit.source.label(),
            unit.project
        ),
        import: None,
        target: Some(unit.project.clone()),
        uncovered_lines: Vec::new(),
    }
}

#[cfg(test)]
mod tests;

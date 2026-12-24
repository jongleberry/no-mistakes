pub mod coverage_paths;
mod findings;
pub mod globs;
pub mod workflow_filters;

use anyhow::Result;
use coverage_paths::coverage_paths;
use findings::{missed_path, not_called};
use no_mistakes_rule_kernel::finding::{sort_by_file_and_message, RuleFinding};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
pub use workflow_filters::{ci_filters_from_parsed_with_sources, CiFilter, WorkflowSelector};

pub const RULE_ID: &str = "vitest-ci-path-coverage";

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub project_filters: BTreeMap<String, Vec<String>>,
    pub source_globs_by_project: BTreeMap<String, Vec<String>>,
    pub workflows: Vec<WorkflowSelector>,
    pub include_vitest_project_globs: Option<bool>,
    pub include_full_suite_triggers: Option<bool>,
    pub explicit_projects_only: bool,
}

#[derive(Debug)]
pub struct CoverageUnit {
    pub project: String,
    pub source: CoverageSource,
    pub patterns: Vec<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CoverageSource {
    TestInclude,
    FullSuiteTrigger,
    ConfiguredSource,
}

impl CoverageSource {
    pub fn label(self) -> &'static str {
        match self {
            CoverageSource::TestInclude => "test include",
            CoverageSource::FullSuiteTrigger => "full-suite trigger",
            CoverageSource::ConfiguredSource => "configured source",
        }
    }

    pub fn uses_all_files(self) -> bool {
        self != CoverageSource::TestInclude
    }
}

pub fn evaluate_units(
    root: &Path,
    opts: &Options,
    files: &[PathBuf],
    all_files: &[PathBuf],
    filters: &[CiFilter],
    mut findings: Vec<RuleFinding>,
    units: &[CoverageUnit],
) -> Result<Vec<RuleFinding>> {
    let by_name = filters.iter().fold(
        BTreeMap::<&str, Vec<&CiFilter>>::new(),
        |mut map, filter| {
            map.entry(&filter.name).or_default().push(filter);
            map
        },
    );
    let fallback = filters
        .first()
        .map(|filter| filter.workflow.as_str())
        .unwrap_or(".github/workflows");
    let mut reported_not_called = BTreeSet::new();
    for unit in units {
        let paths = coverage_paths(
            root,
            unit,
            if unit.source.uses_all_files() {
                all_files
            } else {
                files
            },
        )?;
        let matched = mapped_filters(opts, &unit.project, &by_name);
        if matched.is_empty() {
            if !paths.is_empty() {
                findings.push(missing_mapping_finding(fallback, unit));
            }
            continue;
        }
        for path in paths {
            let listing: Vec<_> = matched
                .iter()
                .copied()
                .filter(|filter| filter.selects(&path.rel))
                .collect();
            if listing
                .iter()
                .any(|filter| filter.workflow_allows(&path.rel))
            {
                continue;
            }
            let Some(filter) = listing.iter().find(|filter| filter.is_not_called()) else {
                findings.push(missed_path(&matched, &listing, unit, path));
                continue;
            };
            if reported_not_called.insert((&unit.project, &filter.workflow, &filter.name)) {
                findings.push(not_called(&unit.project, filter));
            }
        }
    }
    sort_by_file_and_message(&mut findings);
    Ok(findings)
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

pub fn missing_mapping_finding(file: &str, unit: &CoverageUnit) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        rule: RULE_ID.to_string(),
        file: file.to_string(),
        line: 1,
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

use crate::ids::COVERAGE_PATCH as RULE_ID;
use anyhow::{ensure, Result};
use no_mistakes_coverage::NormalizeOptions;
use no_mistakes_rule_kernel::baseline::{
    relative_baseline_path, relative_glob_path, BaselineEntry, BaselineIndex,
};
use no_mistakes_rule_kernel::lcov_providers::has_glob_meta;
use no_mistakes_rule_kernel::paths::is_portably_absolute_path;
use serde::Deserialize;
use std::path::Path;

pub const TARGET: &str = "uncovered-lines";

#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Aggregate {
    #[default]
    Diff,
    File,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LcovProviderMode {
    #[default]
    PreserveHits,
    ExecutableLines,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CoveragePatchRuleOptions {
    pub base: String,
    #[serde(default)]
    pub head: Option<String>,
    #[serde(default)]
    pub ignore_whitespace_eol: bool,
    pub lcov_files: Vec<String>,
    #[serde(default)]
    pub lcov_providers: no_mistakes_rule_kernel::lcov_providers::LcovProviders,
    #[serde(default)]
    pub lcov_provider_mode: LcovProviderMode,
    #[serde(default)]
    pub require_records: bool,
    pub min: u32,
    #[serde(default)]
    pub aggregate: Aggregate,
    #[serde(default)]
    pub baseline_file: Option<String>,
    #[serde(default)]
    pub exceptions: Vec<BaselineEntry>,
    #[serde(default)]
    pub strip_prefixes: Vec<String>,
}

impl CoveragePatchRuleOptions {
    pub fn validate(mut self) -> Result<Self> {
        ensure!(
            !self.base.trim().is_empty(),
            "{RULE_ID}: base must be a Git revision"
        );
        if let Some(head) = &self.head {
            ensure!(
                !head.trim().is_empty(),
                "{RULE_ID}: options.head must be a Git revision"
            );
        }
        ensure!(self.min <= 100, "{RULE_ID}: min must be between 0 and 100");
        ensure!(
            !self.lcov_files.is_empty(),
            "{RULE_ID}: lcovFiles must name at least one report"
        );
        for path in &mut self.lcov_files {
            // Resolution checks that an absolute literal stays inside the repository.
            if is_portably_absolute_path(Path::new(path)) && !has_glob_meta(path) {
                continue;
            }
            *path = relative_glob_path(RULE_ID, "options.lcovFiles", path)?;
        }
        self.lcov_files.sort();
        self.lcov_files.dedup();
        if let Some(path) = &self.baseline_file {
            relative_baseline_path(RULE_ID, "options.baselineFile", path)?;
        }
        for prefix in &self.strip_prefixes {
            ensure!(
                !prefix.trim().is_empty(),
                "{RULE_ID}: options.stripPrefixes entries must not be empty"
            );
            no_mistakes_coverage::normalize_path(
                prefix,
                &NormalizeOptions::default().with_strip_ci_work_prefix(false),
            )
            .map_err(|err| {
                anyhow::anyhow!("{RULE_ID}: invalid options.stripPrefixes entry {prefix:?}: {err}")
            })?;
        }
        BaselineIndex::build(RULE_ID, None, &self.exceptions)?;
        Ok(self)
    }
}

/// Renders sorted line numbers compactly, e.g. `lines 12-14, 20`.
pub fn describe_lines(lines: &[u32]) -> String {
    let mut parts: Vec<String> = Vec::new();
    let mut start = 0;
    while start < lines.len() {
        let mut end = start;
        while end + 1 < lines.len() && lines[end + 1] == lines[end] + 1 {
            end += 1;
        }
        parts.push(if end == start {
            lines[start].to_string()
        } else {
            format!("{}-{}", lines[start], lines[end])
        });
        start = end + 1;
    }
    let noun = if lines.len() == 1 { "line" } else { "lines" };
    format!("{noun} {}", parts.join(", "))
}

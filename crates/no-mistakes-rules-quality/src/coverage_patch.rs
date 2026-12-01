use anyhow::{ensure, Result};
use no_mistakes_coverage::{
    merge_into, parse_lcov_bytes, CoverageReport, NormalizeOptions, ParseDiagnostic, ParseOptions,
};
use no_mistakes_rule_kernel::baseline::{relative_baseline_path, BaselineEntry, BaselineIndex};
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde::Deserialize;
use std::collections::BTreeSet;

pub const RULE_ID: &str = "coverage-patch";
pub const TARGET: &str = "uncovered-lines";

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CoveragePatchRuleOptions {
    pub base: String,
    pub lcov_files: Vec<String>,
    pub min: u32,
    #[serde(default)]
    pub baseline_file: Option<String>,
    #[serde(default)]
    pub exceptions: Vec<BaselineEntry>,
}

impl CoveragePatchRuleOptions {
    pub fn validate(mut self) -> Result<Self> {
        ensure!(
            !self.base.trim().is_empty(),
            "{RULE_ID}: base must be a Git revision"
        );
        ensure!(self.min <= 100, "{RULE_ID}: min must be between 0 and 100");
        ensure!(
            !self.lcov_files.is_empty(),
            "{RULE_ID}: lcovFiles must name at least one report"
        );
        for path in &self.lcov_files {
            relative_baseline_path(RULE_ID, "options.lcovFiles", path)?;
        }
        self.lcov_files.sort();
        self.lcov_files.dedup();
        if let Some(path) = &self.baseline_file {
            relative_baseline_path(RULE_ID, "options.baselineFile", path)?;
        }
        BaselineIndex::build(RULE_ID, None, &self.exceptions)?;
        Ok(self)
    }
}

/// Merged line evidence and path normalization shared across all input shards.
pub struct PatchCoverage {
    report: CoverageReport,
    parse: ParseOptions,
}

impl PatchCoverage {
    pub fn new(root: &str) -> Self {
        Self {
            report: CoverageReport::new(),
            parse: ParseOptions::with_normalize(NormalizeOptions::default().with_root(root)),
        }
    }

    pub fn add_lcov(&mut self, source: &[u8]) -> Vec<ParseDiagnostic> {
        let parsed = parse_lcov_bytes(source, &self.parse);
        merge_into(&mut self.report, &parsed.report);
        parsed.diagnostics
    }

    pub fn evaluate(
        &self,
        file: &str,
        added: &BTreeSet<u32>,
        min: u32,
        baseline: &BaselineIndex,
        message: Option<&str>,
    ) -> Option<Vec<RuleFinding>> {
        let record = self.report.files.get(file)?;
        let (mut total, mut missed) = (0usize, Vec::new());
        for &line in added {
            if let Some(&hits) = record.lines.get(&line) {
                total += 1;
                if hits == 0 {
                    missed.push(line);
                }
            }
        }
        if (total - missed.len()) as u128 * 100 >= total as u128 * u128::from(min)
            || baseline
                .get(file, TARGET)
                .is_some_and(|entry| missed.len() <= entry.entry.max as usize)
        {
            return Some(Vec::new());
        }
        let message = message.map_or_else(
        || format!(
            "test this changed line: {}/{} instrumented changed lines are covered; at least {min}% required",
            total - missed.len(),
            total
        ),
        str::to_owned,
    );
        Some(
            missed
                .into_iter()
                .map(|line| RuleFinding {
                    rule: RULE_ID.to_owned(),
                    file: file.to_owned(),
                    line: line as usize,
                    message: message.clone(),
                    import: None,
                    target: Some(TARGET.to_owned()),
                    causes: Vec::new(),
                })
                .collect(),
        )
    }
}

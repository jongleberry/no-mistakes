use anyhow::{ensure, Result};
use no_mistakes_coverage::{
    merge_into, parse_lcov_bytes, CoverageReport, NormalizeOptions, ParseDiagnostic, ParseOptions,
};
use no_mistakes_rule_kernel::baseline::{
    relative_baseline_path, relative_glob_path, BaselineEntry, BaselineIndex,
};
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
    #[serde(default)]
    pub strip_prefixes: Vec<String>,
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
        for path in &mut self.lcov_files {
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

/// Merged line evidence and path normalization shared across all input shards.
pub struct PatchCoverage {
    report: CoverageReport,
    parse: ParseOptions,
}

impl PatchCoverage {
    pub fn new(root: &str) -> Self {
        Self::with_strip_prefixes(root, &[])
    }

    pub fn with_strip_prefixes(root: &str, strip_prefixes: &[String]) -> Self {
        let mut normalize = NormalizeOptions::default().with_root(root);
        for prefix in strip_prefixes {
            normalize = normalize.with_strip_prefix(prefix);
        }
        Self {
            report: CoverageReport::new(),
            parse: ParseOptions::with_normalize(normalize),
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
        excused: impl Fn(u32) -> bool,
    ) -> Option<Vec<RuleFinding>> {
        let record = self.report.files.get(file)?;
        let tally = |skip: &dyn Fn(u32) -> bool| {
            let (mut total, mut missed) = (0usize, Vec::new());
            for &line in added {
                // Only an uncovered line can be excused; a covered one still counts.
                let Some(&hits) = record
                    .lines
                    .get(&line)
                    .filter(|&&hits| hits != 0 || !skip(line))
                else {
                    continue;
                };
                total += 1;
                if hits == 0 {
                    missed.push(line);
                }
            }
            (total, missed)
        };
        let fails = |(total, missed): &(usize, Vec<u32>)| {
            (total - missed.len()) as u128 * 100 < *total as u128 * u128::from(min)
                && !baseline
                    .get(file, TARGET)
                    .is_some_and(|entry| missed.len() <= entry.entry.max as usize)
        };
        let all = tally(&|_| false);
        if !fails(&all) {
            return Some(Vec::new());
        }
        let kept = tally(&excused);
        let finding = |line: u32, message: String, lines: Vec<u32>| RuleFinding {
            rule: RULE_ID.to_owned(),
            file: file.to_owned(),
            line: line as usize,
            message,
            import: None,
            target: Some(TARGET.to_owned()),
            causes: Vec::new(),
            uncovered_lines: lines.iter().map(|&line| line as usize).collect(),
        };
        // Excused lines stay as findings so the disable-directive audit sees the directive consumed.
        let mut findings: Vec<_> = all
            .1
            .iter()
            .filter(|&&line| excused(line))
            .map(|&line| {
                finding(
                    line,
                    "uncovered line excused by a disable directive".to_owned(),
                    vec![line],
                )
            })
            .collect();
        if fails(&kept) {
            let (total, missed) = kept;
            let covered = total - missed.len();
            let message = message.map_or_else(
                || {
                    format!(
                        "test {}: {covered}/{total} instrumented changed lines are covered; at least {min}% required",
                        describe_lines(&missed)
                    )
                },
                str::to_owned,
            );
            findings.push(finding(missed[0], message, missed));
        }
        Some(findings)
    }
}

/// Renders sorted line numbers compactly, e.g. `lines 12-14, 20`.
fn describe_lines(lines: &[u32]) -> String {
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

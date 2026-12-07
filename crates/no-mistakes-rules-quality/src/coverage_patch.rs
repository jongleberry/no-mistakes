use no_mistakes_coverage::{
    merge_into, parse_lcov_bytes, CoverageReport, NormalizeOptions, ParseDiagnostic, ParseOptions,
};
use no_mistakes_rule_kernel::baseline::BaselineIndex;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::{BTreeMap, BTreeSet};

mod context;
mod options;
pub use context::PatchEvaluationContext;
use options::describe_lines;
pub use options::CoveragePatchRuleOptions;

pub const RULE_ID: &str = "coverage-patch";
pub const TARGET: &str = "uncovered-lines";

/// Merged line evidence, per-shard line maps, and path normalization shared across all input shards.
pub struct PatchCoverage {
    report: CoverageReport,
    shards: Vec<BTreeMap<String, BTreeMap<u32, u64>>>,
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
            shards: Vec::new(),
            parse: ParseOptions::with_normalize(normalize),
        }
    }

    pub fn add_lcov(&mut self, source: &[u8]) -> Vec<ParseDiagnostic> {
        let parsed = parse_lcov_bytes(source, &self.parse);
        merge_into(&mut self.report, &parsed.report);
        if !parsed.report.files.is_empty() {
            let shard_lines = parsed
                .report
                .files
                .into_iter()
                .map(|(file, coverage)| (file, coverage.lines))
                .collect();
            self.shards.push(shard_lines);
        }
        parsed.diagnostics
    }

    /// Returns candidate lines whose merged count is zero and that were omitted
    /// by at least one shard with positive execution hits elsewhere in `file`.
    pub fn shards_omitting_zero_lines(
        &self,
        file: &str,
        added: &BTreeSet<u32>,
    ) -> BTreeMap<u32, Vec<&BTreeMap<u32, u64>>> {
        let mut out = BTreeMap::new();
        if self.shards.len() < 2 {
            return out;
        }
        let Some(record) = self.report.files.get(file) else {
            return out;
        };
        for &line in added {
            if record.lines.get(&line).copied() != Some(0) {
                continue;
            }
            let omitting: Vec<&BTreeMap<u32, u64>> = self
                .shards
                .iter()
                .filter_map(|shard| {
                    let lines = shard.get(file)?;
                    (!lines.contains_key(&line) && lines.values().any(|&hits| hits > 0))
                        .then_some(lines)
                })
                .collect();
            if !omitting.is_empty() {
                out.insert(line, omitting);
            }
        }
        out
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
        self.evaluate_with_reconciled(
            PatchEvaluationContext {
                file,
                added,
                min,
                baseline,
                message,
                reconciled: &BTreeSet::new(),
            },
            excused,
        )
    }

    pub fn evaluate_with_reconciled(
        &self,
        input: PatchEvaluationContext<'_>,
        excused: impl Fn(u32) -> bool,
    ) -> Option<Vec<RuleFinding>> {
        let PatchEvaluationContext {
            file,
            added,
            min,
            baseline,
            message,
            reconciled,
        } = input;
        let record = self.report.files.get(file)?;
        let tally = |skip: &dyn Fn(u32) -> bool| {
            let (mut total, mut missed) = (0usize, Vec::new());
            for &line in added {
                let Some(&raw_hits) = record.lines.get(&line) else {
                    continue;
                };
                let hits = if raw_hits == 0 && reconciled.contains(&line) {
                    1
                } else {
                    raw_hits
                };
                // Only an uncovered line can be excused; a covered one still counts.
                if hits == 0 && skip(line) {
                    continue;
                }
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

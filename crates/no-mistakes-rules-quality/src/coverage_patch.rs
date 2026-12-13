use no_mistakes_coverage::{
    merge_into, parse_lcov_bytes, CoverageReport, NormalizeOptions, ParseDiagnostic, ParseOptions,
};
use no_mistakes_rule_kernel::baseline::BaselineIndex;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::{BTreeMap, BTreeSet};

mod aggregate;
mod context;
mod options;
use aggregate::evaluate_pool;
pub use aggregate::FileCoverage;
pub use context::PatchEvaluationContext;
use options::describe_lines;
pub use options::{Aggregate, CoveragePatchRuleOptions};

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
        let file = self.measure(
            input.file,
            input.added,
            input.reconciled,
            input.baseline,
            excused,
        )?;
        Some(evaluate_pool(&[file], None, input.min, input.message))
    }
}

impl CoveragePatchRuleOptions {
    pub fn evaluate(
        &self,
        files: &[FileCoverage<'_>],
        entry: Option<&str>,
        message: Option<&str>,
    ) -> Vec<RuleFinding> {
        match self.aggregate {
            Aggregate::Diff => evaluate_pool(files, entry, self.min, message),
            Aggregate::File => files
                .chunks(1)
                .flat_map(|file| evaluate_pool(file, None, self.min, message))
                .collect(),
        }
    }
}

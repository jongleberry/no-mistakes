use no_mistakes_coverage::{
    merge_into, parse_lcov_bytes, CoverageReport, NormalizeOptions, ParseDiagnostic, ParseOptions,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeMap;

mod aggregate;
mod options;
use aggregate::evaluate_pool;
pub use aggregate::FileCoverage;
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

    /// Borrow the merged line hits for a path normalized by the patch loader.
    pub fn line_hits(&self, file: &str) -> Option<&BTreeMap<u32, u64>> {
        self.report.files.get(file).map(|record| &record.lines)
    }

    /// Borrow each nonempty shard's path-to-line map.
    pub fn shards(&self) -> &[BTreeMap<String, BTreeMap<u32, u64>>] {
        &self.shards
    }
}

impl CoveragePatchRuleOptions {
    pub fn evaluate(
        &self,
        files: &[FileCoverage<'_>],
        entry: Option<&str>,
        message: Option<&str>,
    ) -> (Vec<RuleFinding>, Vec<bool>) {
        match self.aggregate {
            Aggregate::Diff => evaluate_pool(files, entry, self.min, message),
            Aggregate::File => {
                let mut findings = Vec::new();
                let mut used = vec![false; files.len()];
                for (index, file) in files.iter().enumerate() {
                    let (pool_findings, pool_used) =
                        evaluate_pool(std::slice::from_ref(file), None, self.min, message);
                    findings.extend(pool_findings);
                    used[index] = pool_used[0];
                }
                (findings, used)
            }
        }
    }
}

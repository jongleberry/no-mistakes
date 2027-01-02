use no_mistakes_coverage::{
    merge_into, parse_lcov_bytes, CoverageReport, NormalizeOptions, ParseDiagnostic, ParseOptions,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeMap;

pub mod executable;
pub mod lcov_files;
mod reconcile_inputs;
pub mod v8_reconcile;

pub use executable::first_executable_changed_line;
pub use lcov_files::resolve_lcov_files;
pub use reconcile_inputs::{measure, shards_omitting_zero_lines, unavailable};
pub use v8_reconcile::reconciled_lines;

mod aggregate;
use aggregate::evaluate_pool;
pub use aggregate::FileCoverage;
pub use no_mistakes_testing_engine::coverage_patch::{
    describe_lines, Aggregate, CoveragePatchRuleOptions, LcovProviderMode, TARGET,
};
pub use no_mistakes_testing_engine::ids::COVERAGE_PATCH as RULE_ID;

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
        self.add_filtered(source, |_, _| {})
    }

    pub fn add_filtered(
        &mut self,
        source: &[u8],
        filter: impl Fn(&str, &mut BTreeMap<u32, u64>),
    ) -> Vec<ParseDiagnostic> {
        let mut parsed = parse_lcov_bytes(source, &self.parse);
        for (file, record) in &mut parsed.report.files {
            filter(file, &mut record.lines);
        }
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

pub fn evaluate(
    options: &CoveragePatchRuleOptions,
    files: &[FileCoverage<'_>],
    entry: Option<&str>,
    message: Option<&str>,
) -> (Vec<RuleFinding>, Vec<bool>) {
    match options.aggregate {
        Aggregate::Diff => evaluate_pool(files, entry, options.min, message),
        Aggregate::File => {
            let mut findings = Vec::new();
            let mut used = vec![false; files.len()];
            for (index, file) in files.iter().enumerate() {
                let (pool_findings, pool_used) =
                    evaluate_pool(std::slice::from_ref(file), None, options.min, message);
                findings.extend(pool_findings);
                used[index] = pool_used[0];
            }
            (findings, used)
        }
    }
}

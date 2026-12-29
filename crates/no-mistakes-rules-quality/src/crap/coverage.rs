use no_mistakes_coverage::{
    merge_into, parse_lcov_bytes, CoverageReport, NormalizeOptions, ParseDiagnosticKind,
    ParseOptions,
};
use std::collections::{BTreeMap, BTreeSet};

/// Merged LCOV evidence for scoring spans.
pub struct LineCoverage {
    body_starts: BTreeMap<String, BTreeMap<String, u32>>,
    report: CoverageReport,
    pub(super) no_usable_input: bool,
    unusable: BTreeSet<String>,
    has_unattributed_diagnostics: bool,
    unattributable_records: bool,
    options: ParseOptions,
}

impl LineCoverage {
    pub fn new(root: &str) -> Self {
        Self {
            body_starts: BTreeMap::new(),
            report: CoverageReport::new(),
            no_usable_input: false,
            unusable: BTreeSet::new(),
            has_unattributed_diagnostics: false,
            unattributable_records: false,
            options: ParseOptions::with_normalize(NormalizeOptions::default().with_root(root)),
        }
    }

    /// Merge supplied LCOV inputs. A failed read invalidates the whole pool.
    pub fn from_lcov_inputs(
        root: &str,
        inputs: impl IntoIterator<Item = Option<impl AsRef<[u8]>>>,
    ) -> Self {
        Self::from_reports(
            root,
            inputs.into_iter().map(|input| ("", input)),
            |_, _, _| {},
        )
    }

    pub fn from_reports<'a>(
        root: &str,
        inputs: impl Iterator<Item = (&'a str, Option<impl AsRef<[u8]>>)>,
        filter: impl Fn(&str, &str, &mut BTreeMap<u32, u64>),
    ) -> Self {
        let mut coverage = Self::new(root);
        let mut failed = false;
        let mut usable = false;
        for (name, input) in inputs {
            let Some(input) = input else {
                failed = true;
                continue;
            };
            usable |= coverage.merge_lcov(input.as_ref(), |file, lines| filter(name, file, lines));
        }
        // Keep the established all-shards scoring policy even when a readable
        // shard precedes or follows a missing one.
        if failed {
            coverage = Self::unavailable(root);
        }
        coverage.no_usable_input = !usable;
        coverage
    }

    pub fn mark_unusable(&mut self, files: impl IntoIterator<Item = String>) {
        self.unusable.extend(files);
    }

    pub fn set_body_starts(&mut self, file: String, starts: BTreeMap<String, u32>) {
        self.body_starts.insert(file, starts);
    }

    pub(super) fn body_start(&self, function: &no_mistakes_metrics::FunctionComplexity) -> u32 {
        self.body_starts
            .get(&function.file)
            .and_then(|starts| starts.get(function.body_key().as_ref()))
            .copied()
            .unwrap_or(function.start_line)
    }

    pub fn add_lcov(&mut self, source: &[u8]) {
        if self.merge_lcov(source, |_, _| {}) {
            self.no_usable_input = false;
        }
    }

    fn merge_lcov(
        &mut self,
        source: &[u8],
        filter: impl Fn(&str, &mut BTreeMap<u32, u64>),
    ) -> bool {
        let mut parsed = parse_lcov_bytes(source, &self.options);
        for (file, record) in &mut parsed.report.files {
            filter(file, &mut record.lines);
        }
        let mut invalid = BTreeSet::new();
        let mut attributed = true;
        for diagnostic in parsed.diagnostics {
            self.unattributable_records |= diagnostic.kind == ParseDiagnosticKind::InvalidPath;
            if let Some(path) = diagnostic.record_path {
                invalid.insert(path);
            } else {
                attributed = false;
            }
        }
        let usable = attributed
            && parsed
                .report
                .files
                .iter()
                .any(|(path, data)| !data.lines.is_empty() && !invalid.contains(path));
        self.unusable.extend(invalid);
        self.has_unattributed_diagnostics |= !attributed;
        merge_into(&mut self.report, &parsed.report);
        usable
    }

    /// Coverage for a report that could not be read: nothing in it is evidence about any function.
    pub fn unavailable(root: &str) -> Self {
        let mut coverage = Self::new(root);
        coverage.unattributable_records = true;
        coverage
    }

    /// True when any merged report holds a record for `file`.
    pub(super) fn has_record(&self, file: &str) -> bool {
        self.report.files.contains_key(file)
    }

    pub(super) fn allows_complexity_fallback(&self) -> bool {
        !self.has_unattributed_diagnostics && !self.unattributable_records
    }

    /// True when LCOV for `file` was malformed, so missing lines are not evidence of no records.
    pub(super) fn is_unusable(&self, file: &str) -> bool {
        !self.allows_complexity_fallback() || self.unusable.contains(file)
    }

    pub(super) fn line_hits(&self, file: &str, start: u32, end: u32) -> Option<LineHits> {
        if self.has_unattributed_diagnostics || self.unusable.contains(file) || start > end {
            return None;
        }
        let lines = self.report.files.get(file)?.lines.range(start..=end);
        let (hit, total) = lines.fold((0u32, 0u32), |(hit, total), (_, &count)| {
            (hit + u32::from(count > 0), total + 1)
        });
        (total > 0).then_some(LineHits { hit, total })
    }
}

pub(super) struct LineHits {
    hit: u32,
    total: u32,
}

impl LineHits {
    /// Evidence for a function whose coverage is unknown, scored as fully covered.
    pub(super) const fn assumed_covered() -> Self {
        Self { hit: 1, total: 1 }
    }

    pub(super) fn fraction(&self) -> f64 {
        f64::from(self.hit) / f64::from(self.total)
    }

    pub(super) fn exceeds_score(&self, complexity: u32, limit: u32) -> bool {
        let Some(budget) = limit.checked_sub(complexity) else {
            return true;
        };
        let missed = u128::from(self.total - self.hit);
        let complexity = u128::from(complexity);
        let allowed = u128::from(budget) * u128::from(self.total).pow(3);
        // The ceiling fits in u128 because both factors start as u32.
        (complexity * complexity)
            .checked_mul(missed.pow(3))
            .is_none_or(|risk| risk > allowed)
    }
}

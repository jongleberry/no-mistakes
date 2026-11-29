use no_mistakes_coverage::{
    merge_into, parse_lcov_bytes, CoverageReport, NormalizeOptions, ParseOptions,
};
use std::collections::BTreeSet;

/// Merged LCOV evidence for scoring spans. A malformed record makes its file unscorable.
pub struct LineCoverage {
    report: CoverageReport,
    unusable: BTreeSet<String>,
    options: ParseOptions,
}

impl LineCoverage {
    pub fn new(root: &str) -> Self {
        Self {
            report: CoverageReport::new(),
            unusable: BTreeSet::new(),
            options: ParseOptions::with_normalize(NormalizeOptions::default().with_root(root)),
        }
    }

    pub fn add_lcov(&mut self, source: &[u8]) {
        let parsed = parse_lcov_bytes(source, &self.options);
        self.unusable.extend(
            parsed
                .diagnostics
                .into_iter()
                .filter_map(|item| item.record_path),
        );
        merge_into(&mut self.report, &parsed.report);
    }

    pub fn fraction(&self, file: &str, start: u32, end: u32) -> Option<f64> {
        if self.unusable.contains(file) || start > end {
            return None;
        }
        let lines = self.report.files.get(file)?.lines.range(start..=end);
        let (hit, total) = lines.fold((0u32, 0u32), |(hit, total), (_, &count)| {
            (hit + u32::from(count > 0), total + 1)
        });
        (total > 0).then(|| f64::from(hit) / f64::from(total))
    }
}

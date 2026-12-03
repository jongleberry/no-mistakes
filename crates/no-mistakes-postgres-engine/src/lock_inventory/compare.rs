use super::{
    LockInventoryBaseline, LockInventoryBaselineSite, LockInventoryReport,
    LockInventoryUnanalyzedDelta,
};
use std::collections::{BTreeMap, BTreeSet};

pub fn compare_baseline(
    report: &mut LockInventoryReport,
    baseline: Option<&LockInventoryBaseline>,
) {
    let previous: BTreeMap<_, _> = baseline
        .into_iter()
        .flat_map(|baseline| &baseline.sites)
        .map(|site| (baseline_site_identity(site), site))
        .collect();
    let mut current = BTreeSet::new();
    for site in &report.sites {
        let entry = (
            site.file.as_str(),
            site.category.as_str(),
            site.key.as_str(),
        );
        if !previous.contains_key(&entry) {
            report.added.push(site.clone());
        }
        current.insert(entry);
    }
    let missing: Vec<_> = previous
        .into_iter()
        .filter_map(|(key, entry)| (!current.contains(&key)).then_some(entry))
        .collect();
    let missing_files: BTreeSet<_> = missing.iter().map(|entry| entry.file.as_str()).collect();
    report.failed_scans.extend(
        report
            .observed_parse_failures
            .iter()
            .filter(|gap| missing_files.contains(gap.file.as_str()))
            .cloned(),
    );
    report.failed_scans.sort_unstable();
    report.failed_scans.dedup();
    compare_unanalyzed(report, baseline);
    let allow_removals = if report.baseline_unanalyzed {
        report.unanalyzed_added.is_empty() && report.failed_scans.is_empty()
    } else {
        report.unanalyzed.is_empty()
    };
    if allow_removals {
        report.removed.extend(missing.into_iter().cloned());
    }
}

fn compare_unanalyzed(report: &mut LockInventoryReport, baseline: Option<&LockInventoryBaseline>) {
    let entries = baseline
        .into_iter()
        .flat_map(|baseline| &baseline.unanalyzed);
    if !report.baseline_unanalyzed {
        if report.unanalyzed.is_empty() {
            report
                .unanalyzed_removed
                .extend(entries.map(|entry| LockInventoryUnanalyzedDelta {
                    file: entry.file.clone(),
                    line: entry.line,
                    reason: entry.reason.clone(),
                    baseline_count: entry.count,
                    current_count: 0,
                    growth_lines: BTreeSet::new(),
                }));
            report.unanalyzed_removed.sort();
        }
        return;
    }
    let mut previous = BTreeMap::<_, usize>::new();
    for entry in entries {
        let count = previous
            .entry((entry.file.as_str(), entry.line))
            .or_default();
        *count = count.saturating_add(entry.count);
    }

    let failed: BTreeSet<_> = report.failed_scans.iter().collect();
    let failed_parse_files: BTreeSet<_> = failed
        .iter()
        .filter(|gap| gap.reason == super::PARSE_GAP)
        .map(|gap| gap.file.as_str())
        .collect();
    let mut current = BTreeMap::<_, Vec<_>>::new();
    for gap in &report.unanalyzed {
        let file = gap.file.as_str();
        if failed.contains(gap)
            || (gap.reason == super::PARSE_GAP && failed_parse_files.contains(file))
        {
            continue;
        }
        let site = (file, Some(gap.line));
        let key = if previous.contains_key(&site) || !previous.contains_key(&(file, None)) {
            site
        } else {
            (file, None)
        };
        current.entry(key).or_default().push(gap);
    }
    for (key @ (file, line), mut gaps) in current {
        let current_count = gaps.len();
        let baseline_count = previous.get(&key).copied().unwrap_or(0);
        if current_count > baseline_count {
            gaps.sort_unstable();
            let excess = &gaps[baseline_count..];
            let reasons: BTreeSet<_> = excess.iter().map(|gap| gap.reason.as_str()).collect();
            report.unanalyzed_added.push(LockInventoryUnanalyzedDelta {
                file: file.into(),
                line,
                reason: reasons.into_iter().collect::<Vec<_>>().join(", "),
                baseline_count,
                current_count,
                growth_lines: excess.iter().map(|gap| gap.line).collect(),
            });
        }
    }
    report.unanalyzed_added.sort();
}

pub fn baseline_site_identity(site: &LockInventoryBaselineSite) -> (&str, &str, &str) {
    (&site.file, &site.category, &site.key)
}

use super::{
    LockInventoryBaseline, LockInventoryBaselineSite, LockInventoryReport,
    LockInventoryUnanalyzedDelta,
};
use std::collections::{BTreeMap, BTreeSet};

pub fn compare_baseline(
    report: &mut LockInventoryReport,
    baseline: Option<&LockInventoryBaseline>,
) {
    compare_unanalyzed(report, baseline);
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
    let allow_removals = if report.baseline_unanalyzed {
        report.unanalyzed_added.is_empty()
    } else {
        report.unanalyzed.is_empty()
    };
    if allow_removals {
        report.removed.extend(
            previous
                .into_iter()
                .filter(|(key, _)| !current.contains(key))
                .map(|(_, entry)| entry.clone()),
        );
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

    let mut current = BTreeMap::<_, (usize, BTreeSet<&str>)>::new();
    for gap in &report.unanalyzed {
        let file = gap.file.as_str();
        let site = (file, Some(gap.line));
        let key = if previous.contains_key(&site) || !previous.contains_key(&(file, None)) {
            site
        } else {
            (file, None)
        };
        let (count, reasons) = current.entry(key).or_default();
        *count += 1;
        reasons.insert(&gap.reason);
    }
    for (key @ (file, line), (current_count, reasons)) in current {
        let baseline_count = previous.get(&key).copied().unwrap_or(0);
        if current_count > baseline_count {
            report.unanalyzed_added.push(LockInventoryUnanalyzedDelta {
                file: file.into(),
                line,
                reason: reasons.into_iter().collect::<Vec<_>>().join(", "),
                baseline_count,
                current_count,
            });
        }
    }
}

pub fn baseline_site_identity(site: &LockInventoryBaselineSite) -> (&str, &str, &str) {
    (&site.file, &site.category, &site.key)
}

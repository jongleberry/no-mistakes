use super::{LockInventoryBaseline, LockInventoryBaselineSite, LockInventoryReport};
use std::collections::{BTreeMap, BTreeSet};

mod unanalyzed;

pub fn compare_baseline(
    report: &mut LockInventoryReport,
    baseline: Option<&LockInventoryBaseline>,
) {
    let previous: BTreeMap<_, _> = baseline
        .into_iter()
        .flat_map(|baseline| &baseline.sites)
        .map(|site| (baseline_site_identity(site), site))
        .collect();
    // A routine and plain SQL can now share a counter. Replay the entire
    // group only when a prefixed key is present, so neither spends #1 twice.
    let legacy_groups: BTreeSet<_> = report
        .sites
        .iter()
        .filter_map(|site| {
            let old = report.legacy_sites.get(&site.key)?;
            let identity = (site.file.as_str(), site.category.as_str(), old.key.as_str());
            (old.changed && previous.contains_key(&identity)).then_some(old.group)
        })
        .collect();
    let mut current = BTreeSet::new();
    for site in &report.sites {
        let key = report
            .legacy_sites
            .get(&site.key)
            .filter(|old| legacy_groups.contains(&old.group))
            .map_or(site.key.as_str(), |old| old.key.as_str());
        let entry = (site.file.as_str(), site.category.as_str(), key);
        if !current.insert(entry) || !previous.contains_key(&entry) {
            report.added.push(site.clone());
        }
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
    unanalyzed::compare_unanalyzed(report, baseline);
    let allow_removals = if report.baseline_unanalyzed {
        report.unanalyzed_added.is_empty() && report.failed_scans.is_empty()
    } else {
        report.unanalyzed.is_empty()
    };
    if allow_removals {
        report.removed.extend(missing.into_iter().cloned());
    }
}

pub fn baseline_site_identity(site: &LockInventoryBaselineSite) -> (&str, &str, &str) {
    (&site.file, &site.category, &site.key)
}

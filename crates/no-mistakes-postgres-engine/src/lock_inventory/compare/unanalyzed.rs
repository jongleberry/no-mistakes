use super::super::{
    LockInventoryBaseline, LockInventoryReport, LockInventoryUnanalyzedDelta, PARSE_GAP,
};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn compare_unanalyzed(
    report: &mut LockInventoryReport,
    baseline: Option<&LockInventoryBaseline>,
) {
    let entries = baseline
        .into_iter()
        .flat_map(|baseline| &baseline.unanalyzed);
    if !report.baseline_unanalyzed {
        if report.unanalyzed.is_empty() {
            report
                .unanalyzed_removed
                .extend(entries.map(|entry| LockInventoryUnanalyzedDelta {
                    file: entry.file.clone(),
                    key: entry.key.clone(),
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
    let mut previous = BTreeMap::<AllowanceKey<'_>, Allowance<'_>>::new();
    for entry in entries {
        let key = if let Some(key) = entry.key.as_deref() {
            AllowanceKey::Keyed(entry.file.as_str(), key)
        } else if let Some(line) = entry.line {
            AllowanceKey::Line(entry.file.as_str(), line)
        } else {
            AllowanceKey::File(entry.file.as_str())
        };
        let allowance = previous.entry(key).or_default();
        allowance.count = allowance.count.saturating_add(entry.count);
        allowance.reasons.insert(entry.reason.as_str());
    }

    let failed: BTreeSet<_> = report
        .failed_scans
        .iter()
        .map(|gap| (gap.file.as_str(), gap.line, gap.reason.as_str()))
        .collect();
    let failed_parse_files: BTreeSet<_> = report
        .failed_scans
        .iter()
        .filter(|gap| gap.reason == PARSE_GAP)
        .map(|gap| gap.file.as_str())
        .collect();
    // Select the original numbering only for runtime groups with a
    // matching type-bearing key. Other groups may already be migrated.
    let legacy_groups: BTreeSet<_> = report
        .unanalyzed
        .iter()
        .filter_map(|gap| {
            let key = gap.key.as_deref()?;
            let old = report.original_keys.get(key)?;
            (old.changed && previous.contains_key(&AllowanceKey::Keyed(&gap.file, &old.key)))
                .then_some(old.group)
        })
        .collect();
    let mut current = BTreeMap::<AllowanceKey<'_>, Vec<_>>::new();
    for gap in &report.unanalyzed {
        let file = gap.file.as_str();
        if failed.contains(&(file, gap.line, gap.reason.as_str()))
            || (gap.reason == PARSE_GAP && failed_parse_files.contains(file))
        {
            continue;
        }
        let identity = gap.key.as_deref().map(|key| {
            report
                .original_keys
                .get(key)
                .filter(|old| legacy_groups.contains(&old.group))
                .map_or(key, |old| old.key.as_str())
        });
        let key = match_allowance_key(&previous, file, gap.line, identity);
        current.entry(key).or_default().push(gap);
    }
    for (&key, gaps) in &mut current {
        let current_count = gaps.len();
        let baseline_count = previous.get(&key).map_or(0, |entry| entry.count);
        if current_count > baseline_count {
            gaps.sort_unstable();
            let excess = &gaps[baseline_count..];
            let reasons: BTreeSet<_> = excess.iter().map(|gap| gap.reason.as_str()).collect();
            report.unanalyzed_added.push(delta_for_key(
                key,
                reasons.into_iter().collect::<Vec<_>>().join(", "),
                baseline_count,
                current_count,
                excess.iter().map(|gap| gap.line).collect(),
            ));
        }
    }
    report.unanalyzed_added.sort();
    if report.failed_scans.is_empty() {
        for (key, allowance) in previous {
            let current_count = current.get(&key).map_or(0, Vec::len);
            if current_count < allowance.count {
                report.unanalyzed_removed.push(delta_for_key(
                    key,
                    allowance.reasons.into_iter().collect::<Vec<_>>().join(", "),
                    allowance.count,
                    current_count,
                    BTreeSet::new(),
                ));
            }
        }
        report.unanalyzed_removed.sort();
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum AllowanceKey<'a> {
    Keyed(&'a str, &'a str),
    Line(&'a str, usize),
    File(&'a str),
}

#[derive(Default)]
struct Allowance<'a> {
    count: usize,
    reasons: BTreeSet<&'a str>,
}

fn match_allowance_key<'a>(
    previous: &BTreeMap<AllowanceKey<'_>, Allowance<'_>>,
    file: &'a str,
    line: usize,
    gap_key: Option<&'a str>,
) -> AllowanceKey<'a> {
    if let Some(key) = gap_key {
        let keyed = AllowanceKey::Keyed(file, key);
        if previous.contains_key(&keyed) {
            return keyed;
        }
        if previous.contains_key(&AllowanceKey::Line(file, line)) {
            return AllowanceKey::Line(file, line);
        }
        if previous.contains_key(&AllowanceKey::File(file)) {
            return AllowanceKey::File(file);
        }
        return keyed;
    }
    if previous.contains_key(&AllowanceKey::Line(file, line))
        || !previous.contains_key(&AllowanceKey::File(file))
    {
        AllowanceKey::Line(file, line)
    } else {
        AllowanceKey::File(file)
    }
}

fn delta_for_key(
    key: AllowanceKey<'_>,
    reason: String,
    baseline_count: usize,
    current_count: usize,
    growth_lines: BTreeSet<usize>,
) -> LockInventoryUnanalyzedDelta {
    let (file, key, line) = match key {
        AllowanceKey::Keyed(file, key) => (file.into(), Some(key.into()), None),
        AllowanceKey::Line(file, line) => (file.into(), None, Some(line)),
        AllowanceKey::File(file) => (file.into(), None, None),
    };
    LockInventoryUnanalyzedDelta {
        file,
        key,
        line,
        reason,
        baseline_count,
        current_count,
        growth_lines,
    }
}

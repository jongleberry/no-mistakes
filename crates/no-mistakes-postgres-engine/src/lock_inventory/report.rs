use super::{FileInventory, Gap, LockInventoryReport, LockInventorySite, UnanalyzedLockSite};
use std::collections::BTreeMap;

pub fn build_report(
    baseline_file: &str,
    baseline_unanalyzed: bool,
    reason_window: Option<usize>,
    mut rows: Vec<(String, FileInventory)>,
) -> LockInventoryReport {
    rows.sort_unstable_by(|(left, _), (right, _)| left.cmp(right));
    let mut report = LockInventoryReport {
        sites: Vec::new(),
        reason_counts: BTreeMap::new(),
        counts: BTreeMap::new(),
        unanalyzed: Vec::new(),
        unanalyzed_by_reason: BTreeMap::new(),
        unanalyzed_by_directory: BTreeMap::new(),
        baseline_file: baseline_file.to_owned(),
        baseline_unanalyzed,
        added: Vec::new(),
        removed: Vec::new(),
        unmarked: Vec::new(),
        unanalyzed_added: Vec::new(),
        unanalyzed_removed: Vec::new(),
        baseline_updated: false,
        failed_scans: Vec::new(),
        legacy_sites: BTreeMap::new(),
        original_keys: BTreeMap::new(),
        observed_parse_failures: Vec::new(),
    };
    for (file, row) in rows {
        append_file(&mut report, &file, row, reason_window);
    }
    report.unanalyzed.sort_unstable();
    report
}

fn append_file(
    report: &mut LockInventoryReport,
    file: &str,
    mut row: FileInventory,
    reason_window: Option<usize>,
) {
    if let Some(reason) = row.scan_failure {
        report.failed_scans.push(UnanalyzedLockSite {
            file: file.into(),
            line: 1,
            reason: reason.into(),
            key: None,
        });
        row.gaps.push(Gap {
            line: 1,
            reason,
            fingerprint: String::new(),
        });
    }
    for line in row.parse_failure_lines {
        let failure = UnanalyzedLockSite {
            file: file.into(),
            line,
            reason: super::PARSE_GAP.into(),
            key: None,
        };
        if row.native_scan_failed {
            report.failed_scans.push(failure.clone());
        }
        report.observed_parse_failures.push(failure);
    }
    row.sites.sort_unstable();
    let migrate = row
        .sites
        .iter()
        .any(|site| site.legacy_fingerprint.is_some());
    let mut legacy_ordinals = BTreeMap::new();
    let mut ordinals = BTreeMap::new();
    for site in &row.sites {
        let (hash, ordinal) = ordinals
            .entry((&site.category, &site.fingerprint))
            .or_insert_with(|| (fingerprint(&[file, &site.category, &site.fingerprint]), 0));
        *ordinal += 1;
        *report.counts.entry(site.category.clone()).or_insert(0) += 1;
        let mut entry = LockInventorySite {
            reason_category: None,
            other: None,
            file: file.into(),
            line: site.line.max(1),
            category: site.category.clone(),
            key: format!("{hash:032x}#{ordinal}"),
        };
        if migrate {
            let legacy = site
                .legacy_fingerprint
                .as_ref()
                .unwrap_or(&site.fingerprint);
            let (old_hash, old) = legacy_ordinals
                .entry((&site.category, legacy))
                .or_insert_with(|| (fingerprint(&[file, &site.category, legacy]), 0));
            *old += 1;
            report.legacy_sites.insert(
                entry.key.clone(),
                super::OriginalKey {
                    group: *hash,
                    changed: *old_hash != *hash,
                    key: format!("{old_hash:032x}#{old}"),
                },
            );
        }
        if let Some(window) =
            reason_window.filter(|_| !matches!(entry.category.as_str(), "nowait" | "skip-locked"))
        {
            let reason = site.routine_reason.as_ref().map_or_else(
                || {
                    row.reason_lines
                        .range(entry.line.saturating_sub(window)..=entry.line)
                        .next_back()
                        .map(|(_, reason)| reason)
                },
                Option::as_ref,
            );
            if let Some(reason) = reason {
                if let Some(category) = &reason.category {
                    *report.reason_counts.entry(category.clone()).or_default() += 1;
                    entry.reason_category = Some(category.clone());
                    entry.other = reason.other.clone();
                }
            } else {
                report.unmarked.push(entry.clone());
            }
        }
        report.sites.push(entry);
    }
    if !row.gaps.is_empty() {
        let directory = file_directory(file);
        *report
            .unanalyzed_by_directory
            .entry(directory.into())
            .or_insert(0) += row.gaps.len();
    }
    row.gaps.sort_unstable();
    let mut gap_ordinals = BTreeMap::new();
    let mut original_ordinals = BTreeMap::new();
    for gap in row.gaps {
        let runtime = row
            .runtime_calls
            .get(&gap.fingerprint)
            .unwrap_or(&gap.fingerprint);
        let (hash, ordinal) = gap_ordinals
            .entry(runtime.clone())
            .or_insert_with(|| (fingerprint(&[file, runtime]), 0));
        *ordinal += 1;
        let key = format!("{hash:032x}#{ordinal}");
        if !row.runtime_calls.is_empty() {
            // Plain and generic calls can now share a counter. Replay both
            // original counters so either ordering consumes each key once.
            let (old_hash, original) = original_ordinals
                .entry(gap.fingerprint.clone())
                .or_insert_with(|| (fingerprint(&[file, &gap.fingerprint]), 0));
            *original += 1;
            report.original_keys.insert(
                key.clone(),
                super::OriginalKey {
                    group: *hash,
                    changed: *old_hash != *hash,
                    key: format!("{old_hash:032x}#{original}"),
                },
            );
        }
        *report
            .unanalyzed_by_reason
            .entry(gap.reason.into())
            .or_insert(0) += 1;
        report.unanalyzed.push(UnanalyzedLockSite {
            file: file.into(),
            line: gap.line.max(1),
            reason: gap.reason.into(),
            key: Some(key),
        });
    }
}

fn file_directory(file: &str) -> &str {
    file.rsplit_once('/').map_or(".", |(dir, _)| dir)
}

fn fingerprint(parts: &[&str]) -> u128 {
    const FNV_OFFSET: u128 = 0x6c62272e07bb014262b821756295c58d;
    const FNV_PRIME: u128 = 0x0000000001000000000000000000013b;
    let bytes = parts.iter().flat_map(|part| {
        (part.len() as u64)
            .to_le_bytes()
            .into_iter()
            .chain(part.bytes())
    });
    bytes.fold(FNV_OFFSET, |hash, byte| {
        (hash ^ u128::from(byte)).wrapping_mul(FNV_PRIME)
    })
}

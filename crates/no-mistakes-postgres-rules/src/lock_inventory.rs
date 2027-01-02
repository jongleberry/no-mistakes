use no_mistakes_postgres_engine::lock_inventory::LockInventoryReport;
pub const RULE_ID: &str = "postgres-lock-inventory";
use no_mistakes_rule_kernel::finding::RuleFinding;

/// Deduplicate only findings with the same byte offset and place in inserted text.
pub fn report_findings(report: LockInventoryReport) -> Vec<((usize, usize), RuleFinding)> {
    with_query_gaps(report, |_, _| {})
}

pub fn with_query_gaps(
    report: LockInventoryReport,
    mut record: impl FnMut(&mut RuleFinding, no_mistakes_postgres_engine::lock_inventory::QueryGap),
) -> Vec<((usize, usize), RuleFinding)> {
    let mut findings = Vec::new();
    let mut rows = Vec::new();
    for site in report.unmarked {
        let id = (site.file.clone(), site.key);
        let row = report.inserted_rows.get(&id).copied().unwrap_or_default();
        rows.push((row, finding(
            site.file,
            site.line,
            format!(
                "PostgreSQL lock site ({}) is missing the configured reason marker; explain why the lock is needed beside the query",
                site.category
            ),
            "missing-reason-comment".into(),
        )));
    }
    for site in report.added {
        findings.push(finding(
            site.file,
            site.line,
            format!(
                "new PostgreSQL lock site ({}, {}). Remove the lock or record the reviewed site in the baseline",
                site.category, site.key
            ),
            site.category,
        ));
    }
    if report.baseline_unanalyzed {
        for scan in &report.failed_scans {
            findings.push(finding(
                scan.file.clone(),
                scan.line,
                format!("incomplete PostgreSQL lock inventory ({}). Restore source analysis before rewriting the baseline", scan.reason),
                "unanalyzable".into(),
            ));
        }
        for delta in &report.unanalyzed_added {
            for &line in &delta.growth_lines {
                findings.push(finding(
                    delta.file.clone(),
                    line,
                    format!(
                        "unanalyzed PostgreSQL lock inputs grew ({}: {} current, {} baselined). Make the configured SQL or helper call statically analyzable or record the reviewed count in the baseline",
                        delta.reason, delta.current_count, delta.baseline_count
                    ),
                    "unanalyzable".into(),
                ));
            }
        }
    } else {
        for gaps in report
            .unanalyzed
            .chunk_by(|a, b| a.file == b.file && a.line == b.line && a.reason == b.reason)
        {
            for (index, gap) in gaps.iter().enumerate() {
                let reason = if gaps.len() == 1 {
                    gap.reason.clone()
                } else {
                    format!("{}, occurrence {} of {}", gap.reason, index + 1, gaps.len())
                };
                let mut row = finding(
                    gap.file.clone(),
                    gap.line,
                    format!(
                        "incomplete PostgreSQL lock inventory ({reason}). Make the configured SQL or helper call statically analyzable"
                    ),
                    "unanalyzable".into(),
                );
                if let Some(&query) = gap.key.as_ref().and_then(|key| report.query_gaps.get(key)) {
                    record(&mut row, query);
                }
                findings.push(row);
            }
        }
    }
    let removed_sites = report.removed.len();
    let removed_unanalyzed: usize = report
        .unanalyzed_removed
        .iter()
        .map(|delta| delta.baseline_count - delta.current_count)
        .sum();
    if let Some(summary) = stale_baseline_summary(removed_sites, removed_unanalyzed) {
        findings.push(finding(
            report.baseline_file,
            1,
            format!(
                "stale PostgreSQL lock baseline contains {summary}. Run `no-mistakes postgres lock-inventory --write-baseline` after resolving any new sites"
            ),
            "stale-baseline".into(),
        ));
    }
    rows.extend(
        findings
            .into_iter()
            .map(|finding| (Default::default(), finding)),
    );
    rows
}

fn stale_baseline_summary(removed_sites: usize, removed_unanalyzed: usize) -> Option<String> {
    match (removed_sites, removed_unanalyzed) {
        (0, 0) => None,
        (sites, 0) => Some(format!("{sites} removed site(s)")),
        (0, unanalyzed) => Some(format!("{unanalyzed} excess unanalyzed input(s)")),
        (sites, unanalyzed) => Some(format!(
            "{sites} removed site(s) and {unanalyzed} excess unanalyzed input(s)"
        )),
    }
}

pub fn finding(file: String, line: usize, message: String, target: String) -> RuleFinding {
    RuleFinding {
        rule: RULE_ID.into(),
        file,
        line,
        message,
        target: Some(target),
        import: None,
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
    }
}
use anyhow::{ensure, Result};
use no_mistakes_postgres_engine::lock_inventory::{baseline_site_identity, LockInventoryBaseline};
use std::collections::BTreeSet;
pub fn validate(baseline: &LockInventoryBaseline) -> Result<()> {
    let mut keys = BTreeSet::new();
    for site in &baseline.sites {
        ensure!(
            !site.file.is_empty() && !site.category.is_empty() && !site.key.is_empty(),
            "empty baseline site identity"
        );
        ensure!(
            keys.insert(baseline_site_identity(site)),
            "duplicate baseline site {} ({})",
            site.key,
            site.file
        );
    }
    let mut unanalyzed_keys = BTreeSet::new();
    let mut unanalyzed_fingerprints = BTreeSet::new();
    for entry in &baseline.unanalyzed {
        ensure!(
            !entry.file.is_empty() && !entry.reason.is_empty(),
            "empty baseline unanalyzed identity"
        );
        ensure!(
            entry.count > 0,
            "baseline unanalyzed count must be positive ({}, {})",
            entry.file,
            entry.reason
        );
        if let Some(key) = entry.key.as_deref() {
            ensure!(!key.is_empty(), "empty baseline unanalyzed identity");
            ensure!(
                entry.line.is_none(),
                "keyed baseline unanalyzed entry cannot specify a line ({}, {})",
                entry.file,
                key
            );
            ensure!(
                entry.count == 1,
                "keyed baseline unanalyzed count must be 1 ({}, {})",
                entry.file,
                key
            );
            ensure!(
                unanalyzed_fingerprints.insert((entry.file.as_str(), key)),
                "duplicate baseline unanalyzed entry {} ({})",
                entry.file,
                key
            );
        } else {
            ensure!(
                entry.line != Some(0),
                "baseline unanalyzed line must be positive"
            );
            ensure!(
                unanalyzed_keys.insert((entry.file.as_str(), entry.line, entry.reason.as_str())),
                "duplicate baseline unanalyzed entry {} ({})",
                entry.file,
                entry.reason
            );
        }
    }
    Ok(())
}

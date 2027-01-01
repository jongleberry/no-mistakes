use no_mistakes::check_ratchet::advisories::SqlFingerprints;
use no_mistakes::codebase::check_facts::CheckFactMap;
use no_mistakes::codebase::postgres::SqlObligationVerdict;
use no_mistakes::codebase::postgres_analysis::SqlAdvisoryOwner;
use no_mistakes::codebase::rules::RuleFinding;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub(super) fn record(
    root: &Path,
    facts: &CheckFactMap,
    rows: &[&SqlObligationVerdict],
    finding: &RuleFinding,
    legacy_message: &str,
    baselines: &mut SqlFingerprints,
) {
    baselines.remember_legacy_message(finding, legacy_message);
    let digest = no_mistakes::codebase::postgres_analysis::hooks().ratchet_sql_digest;
    let statements: BTreeSet<_> = rows
        .iter()
        .filter_map(|row| digest(root, facts, row))
        .collect();
    let reasons: BTreeSet<_> = rows.iter().flat_map(|row| &row.residual_reasons).collect();
    let checks: BTreeSet<_> = rows
        .iter()
        .map(|row| format!("{}:{:?}", row.subcheck, row.status))
        .collect();
    let line_span = rows[0].span;
    let finding_path = no_mistakes::config::resolve(root, Path::new(&finding.file));
    let is_native_sql = finding.file.ends_with(".sql");
    let legacy_key = |owner: &SqlAdvisoryOwner| {
        if is_native_sql {
            return owner.1;
        }
        if let Some(offset) = owner
            .2
            .filter(|offset| (line_span.0..line_span.1).contains(offset))
        {
            return (offset, offset + 1);
        }
        if owner.0 == finding_path {
            let offset = line_span.0.max(owner.1 .0);
            if offset < line_span.1.min(owner.1 .1) {
                return (offset, offset + 1);
            }
        }
        line_span
    };
    let mut owners = BTreeSet::new();
    let mut legacy_details: BTreeMap<_, (BTreeSet<&str>, BTreeSet<String>)> = BTreeMap::new();
    for row in rows {
        let check = format!("{}:{:?}", row.subcheck, row.status);
        for (owner, current, legacy) in
            (no_mistakes::codebase::postgres_analysis::hooks().baseline_advisory_owners)(facts, row)
        {
            let entry = legacy_details.entry(legacy_key(&owner)).or_default();
            entry
                .0
                .extend(row.residual_reasons.iter().map(String::as_str));
            entry.1.insert(check.clone());
            owners.insert((owner, current, legacy));
        }
    }
    if owners.is_empty() {
        let parts = (!statements.is_empty()).then(|| statements.iter().chain(&checks));
        let legacy =
            (!statements.is_empty()).then(|| statements.iter().chain(reasons).chain(&checks));
        baselines.remember(finding, parts, legacy);
        return;
    }
    let entries = owners.into_iter().map(|(owner, current, legacy)| {
        let key = legacy_key(&owner);
        let legacy_fps = legacy.map(|statement| {
            let (group_reasons, group_checks) = &legacy_details[&key];
            let details: Vec<_> = group_reasons
                .iter()
                .copied()
                .chain(group_checks.iter().map(String::as_str))
                .collect();
            vec![SqlFingerprints::owner_digest(&statement, &details)]
        });
        (owner.0, current, legacy_fps)
    });
    baselines.remember_owners(root, finding, entries, checks.iter().map(String::as_str));
}

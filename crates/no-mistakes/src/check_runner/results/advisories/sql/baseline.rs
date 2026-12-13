use no_mistakes::check_ratchet::advisories::SqlFingerprints;
use no_mistakes::codebase::check_facts::CheckFactMap;
use no_mistakes::codebase::postgres::SqlObligationVerdict;
use no_mistakes::codebase::rules::RuleFinding;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub(super) fn record(
    root: &Path,
    facts: &CheckFactMap,
    rows: &[&SqlObligationVerdict],
    finding: &RuleFinding,
    baselines: &mut SqlFingerprints,
) {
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
    let mut owners = BTreeSet::new();
    let mut owner_details: BTreeMap<_, (BTreeSet<&str>, BTreeSet<String>)> = BTreeMap::new();
    for row in rows {
        let check = format!("{}:{:?}", row.subcheck, row.status);
        for (owner, current, legacy) in facts.baseline_advisory_owners(row) {
            let entry = owner_details.entry(owner.clone()).or_default();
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
    let group_details: Vec<_> = reasons
        .into_iter()
        .chain(&checks)
        .map(String::as_str)
        .collect();
    let entries = owners.into_iter().map(|(owner, current, legacy)| {
        let legacy_fps = legacy.map(|statement| {
            let (own_reasons, own_checks) = &owner_details[&owner];
            let own_details: Vec<_> = own_reasons
                .iter()
                .copied()
                .chain(own_checks.iter().map(String::as_str))
                .collect();
            let mut fps = vec![SqlFingerprints::owner_digest(&statement, &own_details)];
            let group_fp = SqlFingerprints::owner_digest(&statement, &group_details);
            if group_fp != fps[0] {
                fps.push(group_fp);
            }
            fps
        });
        (owner.0, current, legacy_fps)
    });
    baselines.remember_owners(root, finding, entries, checks.iter().map(String::as_str));
}

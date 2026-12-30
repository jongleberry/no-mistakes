//! An allow entry the domain proof makes redundant.
use super::evaluate::DomainAccept;
use super::CompiledOptions;
use no_mistakes_core::codebase::postgres::{canonical_key, AllowList, CatalogObjectRef};
use no_mistakes_core::codebase::rules::config_diagnostic::ConfigAnchor;
use no_mistakes_core::codebase::rules::PostgresFindings;
use std::collections::BTreeSet;

pub(super) struct Plan {
    /// The allow list with its config lines.
    pub(super) allow: AllowList,
    pub(super) consumed: Vec<usize>,
    pub(super) findings: PostgresFindings,
}

pub(super) fn note(accepted: &mut BTreeSet<String>, accepts: &[DomainAccept]) {
    for accept in accepts {
        accepted.insert(canonical_key(
            &CatalogObjectRef::Table(accept.table.clone()).to_string(),
        ));
    }
}

pub(super) fn plan(
    findings: &PostgresFindings,
    advice: &PostgresFindings,
    accepted: &BTreeSet<String>,
    opts: &CompiledOptions,
    anchor: &ConfigAnchor,
) -> Plan {
    let mut residual = BTreeSet::new();
    for located in findings.0.iter().chain(advice.0.iter()) {
        if let Some(target) = located.finding.target.as_deref() {
            residual.insert(canonical_key(target));
        }
    }
    let allow = opts.allow.clone().with_config_entries(anchor.entries());
    let mut consumed = Vec::new();
    let mut extra = PostgresFindings::default();
    for (index, key) in allow.entry_keys() {
        if !accepted.contains(key) || residual.contains(key) {
            continue;
        }
        extra.push(allow.stale_entry(index));
        consumed.push(index);
    }
    Plan {
        allow,
        consumed,
        findings: extra,
    }
}

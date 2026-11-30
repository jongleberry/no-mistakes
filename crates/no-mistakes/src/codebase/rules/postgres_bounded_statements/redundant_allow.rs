//! An allow entry the domain proof makes redundant.
use super::evaluate::DomainAccept;
use super::{CompiledOptions, RULE_ID};
use crate::codebase::postgres::{canonical_key, CatalogObjectRef};
use crate::codebase::rules::config_diagnostic::ConfigAnchor;
use crate::codebase::rules::PostgresFindings;
use std::collections::BTreeSet;

pub(super) struct Plan {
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
    let matching_indices = |targets: &BTreeSet<String>| -> BTreeSet<usize> {
        targets
            .iter()
            .flat_map(|target| {
                opts.allow
                    .matching_entries([target.as_str()])
                    .enumerate()
                    .filter_map(|(index, matches)| matches.then_some(index))
            })
            .collect()
    };
    let accepted = matching_indices(accepted);
    let residual = matching_indices(&residual);
    let mut consumed = Vec::new();
    let mut extra = PostgresFindings::default();
    for (index, object) in opts.allow.entry_objects() {
        if !accepted.contains(&index) || residual.contains(&index) {
            continue;
        }
        let line = anchor.option_item_line("allow", index);
        extra.push(anchor.emit(
            RULE_ID,
            line,
            format!("stale {RULE_ID} allow entry: {object}"),
            None,
            Some(object.to_string()),
        ));
        consumed.push(index);
    }
    Plan {
        consumed,
        findings: extra,
    }
}

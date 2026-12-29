use super::super::EmbeddedSqlFileFacts;
use super::package::path_inside;
use super::types::PendingRelativeCall;
use std::path::{Path, PathBuf};
mod diagnostic;
mod transactions;
use transactions::{clear_unproven_transactions, transaction_calls};

/// Keep relative candidates whose resolved file is inside `package_root`.
///
/// `package_root == None` drops every candidate. Confirmed calls are left in place.
pub fn project_relative_scoped_facts(
    facts: &mut EmbeddedSqlFileFacts,
    package_root: Option<&Path>,
    mut resolve: impl FnMut(&str) -> Option<PathBuf>,
) {
    if !facts.pending_relative.needs_projection() {
        facts.pending_relative = Default::default();
        return;
    }
    let mut pending = std::mem::take(&mut facts.pending_relative);
    let mut diagnostic_owners: crate::fx::FxHashSet<u32> = facts
        .undeclared_executor_types
        .iter()
        .filter_map(|entry| entry.owner)
        .collect();
    diagnostic_owners.extend(
        pending
            .calls
            .iter()
            .flat_map(|call| call.owners.iter().copied()),
    );
    let mut kept = vec![false; pending.candidates.len()];
    let mut added_name = false;
    for (index, candidate) in pending.candidates.iter().enumerate() {
        if !candidate.factory
            && !candidate.type_import
            && !diagnostic_owners.contains(&(index as u32))
        {
            continue;
        }
        if package_root.is_none() {
            continue;
        }
        let Some(file) = resolve(&candidate.specifier) else {
            continue;
        };
        if !package_root.is_some_and(|root| path_inside(&file, root)) {
            continue;
        }
        kept[index] = true;
        if candidate.factory {
            facts
                .matched_factory_names
                .push(candidate.imported_name.clone());
            added_name = true;
        }
        if candidate.type_import {
            facts
                .matched_type_names
                .push(candidate.imported_name.clone());
            added_name = true;
        }
    }
    facts.undeclared_executor_types.retain_mut(|entry| {
        let Some(owner) = entry.owner.take() else {
            return true;
        };
        let proven = kept.get(owner as usize).copied().unwrap_or(false);
        proven
    });
    if added_name {
        sort_dedup(&mut facts.matched_factory_names);
        sort_dedup(&mut facts.matched_type_names);
    }
    add_unproven(facts, diagnostic::unproven_queries(&mut pending, &kept));
    transactions::retain_helper_invocations(facts, &kept);
    clear_unproven_transactions(
        transaction_calls(facts).chain(pending.calls.iter_mut().map(|pending| &mut pending.call)),
        &pending.spans,
        &kept,
    );
    if !pending.typed.named_calls.is_empty() {
        for (seq, (span, call)) in std::mem::take(&mut pending.typed.named_calls) {
            if pending.typed.proven.contains(&seq) {
                if let Some(text) = pending.typed.named_text.remove(&seq) {
                    text.apply(facts, span, &call);
                }
                pending.call_spans.insert(seq, span);
                pending.calls.push(PendingRelativeCall {
                    seq,
                    owners: Vec::new(),
                    call,
                });
            }
        }
        pending.calls.sort_by_key(|call| call.seq);
    }
    let mut promoted = pending
        .calls
        .into_iter()
        .filter(|call| pending.typed.proven.contains(&call.seq) || kept_owner(&kept, &call.owners))
        .map(|call| {
            let start = pending
                .call_spans
                .get(&call.seq)
                .copied()
                .unwrap_or_default();
            (call, start)
        })
        .collect::<Vec<_>>();
    if !facts.undeclared_executor_types.is_empty() {
        // Resolver-confirmed receivers already follow the ordinary SQL verdict
        // path, including unanalyzable SQL; do not also report receiver failure.
        let proven_spans: crate::fx::FxHashSet<_> =
            promoted.iter().map(|(_, span)| *span).collect();
        facts
            .undeclared_executor_types
            .retain(|entry| !proven_spans.contains(&entry.span));
    }
    if promoted.is_empty() {
        return;
    }
    transactions::promote_rollback(facts, &mut pending.typed, &promoted);
    transactions::mark_proven_helper_definitions(facts, &mut promoted);
    (facts.calls, facts.call_spans) = merge_calls(
        std::mem::take(&mut facts.calls)
            .into_iter()
            .zip(std::mem::take(&mut facts.call_spans))
            .collect(),
        &pending.confirmed_order,
        promoted,
    );
}

fn add_unproven(
    facts: &mut EmbeddedSqlFileFacts,
    sites: Vec<crate::embedded::UnprovenMemberQuery>,
) {
    if !facts.record_unproven_spans {
        return;
    }
    for site in sites {
        if let Some(ratchet) = &mut facts.ratchet_unproven {
            ratchet.push(site.clone());
        }
        if !site.ratchet_only && !site.suppressed {
            facts.unproven_member_queries.push(site);
        }
    }
}

fn kept_owner(kept: &[bool], owners: &[u32]) -> bool {
    owners
        .iter()
        .any(|owner| kept.get(*owner as usize).copied().unwrap_or(false))
}

fn sort_dedup(names: &mut Vec<String>) {
    names.sort();
    names.dedup();
}

fn merge_calls(
    confirmed: Vec<(super::super::EmbeddedSqlCall, (u32, u32))>,
    order: &[u32],
    promoted: Vec<(PendingRelativeCall, (u32, u32))>,
) -> (Vec<super::super::EmbeddedSqlCall>, Vec<(u32, u32)>) {
    if order.len() != confirmed.len() {
        let mut calls = confirmed;
        calls.extend(
            promoted
                .into_iter()
                .map(|(pending, start)| (pending.call, start)),
        );
        return calls.into_iter().unzip();
    }
    let mut merged = Vec::with_capacity(confirmed.len() + promoted.len());
    let mut confirmed = confirmed.into_iter().zip(order.iter().copied()).peekable();
    let mut pending = promoted.into_iter().peekable();
    loop {
        match (confirmed.peek(), pending.peek()) {
            (Some((_, seq)), Some((call, _))) if call.seq < *seq => {
                let (call, start) = pending.next().expect("peeked pending");
                merged.push((call.call, start));
            }
            (Some(_), _) => merged.push(confirmed.next().expect("peeked confirmed").0),
            (None, Some(_)) => {
                let (call, start) = pending.next().expect("peeked pending");
                merged.push((call.call, start));
            }
            (None, None) => break,
        }
    }
    merged.into_iter().unzip()
}

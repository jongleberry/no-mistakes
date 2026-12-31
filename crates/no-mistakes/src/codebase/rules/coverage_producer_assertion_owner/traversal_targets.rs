use super::{FxHashMap, NodeId, Entry, ObligationKind, ResolvedCallSite, Context, Outcome, generator, unavailable};
use crate::codebase::dependencies::graph::AssertionMember;
use std::collections::BTreeSet;

#[derive(Default)]
pub(in super::super) struct Targets<'a> {
    pub(super) ordinary: FxHashMap<NodeId, Vec<Entry<'a>>>,
    pub(super) required: FxHashMap<NodeId, Vec<Entry<'a>>>,
    pub(super) required_groups: Vec<(ObligationKind, BTreeSet<NodeId>)>,
    pub(super) scoped: BTreeSet<NodeId>,
}

impl<'a> Targets<'a> {
    pub(in super::super) fn add(&mut self, target: &NodeId, entry: Entry<'a>) {
        self.ordinary.entry(target.clone()).or_default().push(entry);
    }

    pub(in super::super) fn add_scoped(&mut self, target: &NodeId) {
        self.scoped.insert(target.clone());
        self.add(target, Entry::default());
    }

    pub(in super::super) fn add_contract_alternatives(&mut self, owners: BTreeSet<NodeId>) {
        self.add_group(ObligationKind::DirectContracts, owners);
    }

    pub(in super::super) fn retain_proven_targets(&mut self, site: &ResolvedCallSite) {
        self.scoped.extend(site.target_nodes().cloned());
    }

    fn require_target(&mut self, target: &NodeId, entry: Entry<'a>) {
        let entries = self.required.entry(target.clone()).or_default();
        if !entries.contains(&entry) {
            entries.push(entry);
            self.scoped.insert(target.clone());
        }
    }

    fn add_group(&mut self, kind: ObligationKind, owners: BTreeSet<NodeId>) {
        self.scoped.extend(owners.iter().cloned());
        let entry = (kind, owners);
        if !self.required_groups.contains(&entry) {
            self.required_groups.push(entry);
        }
    }

    pub(in super::super) fn require(
        &mut self,
        (cx, node): (&Context<'_, '_>, &NodeId),
        (dispatch_site, table_site): (&ResolvedCallSite, &ResolvedCallSite),
        members: &'a [AssertionMember],
        out: &mut Outcome,
    ) {
        if members.is_empty() {
            return;
        }
        let assertions = &cx.options.assertions;
        let mut unknown = table_site.has_unknown_target();
        for (alternative, member) in table_site.alternatives().iter().zip(members) {
            if alternative.has_unknown_target() {
                // A known fallback does not establish what this member executes.
                unknown = true;
                continue;
            }
            for candidate in alternative.targets() {
                if candidate.node.is_none_or(|node| !generator(node, cx.facts))
                    && assertions.iter().any(|selector| selector.matches_target(candidate.target))
                {
                    out.assertion = true;
                } else if let Some(target) = candidate.node {
                    self.require_target(target, Entry::member(member));
                } else {
                    let mut matched = BTreeSet::new();
                    for contract in cx.contracts {
                        if contract.matches_member(node, candidate.target) {
                            let file = contract.to.as_file().expect("callable file");
                            if unavailable(file, cx.facts) {
                                out.record_source_failure(file, cx.facts);
                            }
                            matched.insert(contract.to.clone());
                        }
                    }
                    if matched.is_empty() {
                        unknown = true;
                    } else {
                        // Duplicate contracts for one `(producer, via)` pair act as alternatives.
                        // Configured owners do not receive the runner's arguments.
                        self.add_group(ObligationKind::RequiredTable, matched);
                    }
                }
            }
        }
        if unknown {
            out.unresolved_members = true;
            out.dispatch(dispatch_site, "runner table member target is unknown");
        }
    }
}

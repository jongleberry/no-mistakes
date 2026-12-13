use super::*;
use crate::codebase::dependencies::graph::{AssertionMember, ForwardedAssertionSite};
use std::collections::BTreeSet;

#[derive(Default)]
pub(in super::super) struct Targets<'a> {
    pub(super) ordinary: FxHashMap<NodeId, Vec<Entry<'a>>>,
    pub(super) required: FxHashMap<NodeId, Vec<Entry<'a>>>,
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

    pub(in super::super) fn require(
        &mut self,
        (cx, node): (&Context<'_, '_>, &NodeId),
        (dispatch_site, table): (&ResolvedCallSite, &'a ForwardedAssertionSite),
        members: &'a [AssertionMember],
        out: &mut Outcome,
    ) {
        if members.is_empty() {
            return;
        }
        let assertions = &cx.options.assertions;
        let mut unknown = table.site.has_unknown_target();
        for (alternative, member) in table.site.alternatives.iter().zip(members) {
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
                    let mut matched = false;
                    for contract in cx.contracts {
                        if contract.matches_member(node, candidate.target) {
                            // The configured owner does not receive the runner's arguments.
                            self.require_target(&contract.to, Entry::default());
                            matched = true;
                        }
                    }
                    unknown |= !matched;
                }
            }
        }
        if unknown {
            out.unresolved_members = true;
            out.dispatch(dispatch_site, "runner table member target is unknown");
        }
    }
}

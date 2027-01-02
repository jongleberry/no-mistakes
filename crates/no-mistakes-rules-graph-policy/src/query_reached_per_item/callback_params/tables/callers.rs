//! The calls that pass a table to a function that picks from it. Each is judged
//! like a call that passes one callback: a finding when a function of the table
//! reaches a sink, and an advisory when a call made what cannot be read.
use super::super::effect_index::skips;
use super::super::propagate::repetition_within;
use super::super::resolve_import::CallbackSinks;
use super::super::{node_callable_key, ArgOutcome, CallbackArgCandidate, EffectParamIndex, Route};
use super::passed::Passed;
use super::{TableCalls, TableScope};
use no_mistakes_core::codebase::dependencies::extract::CallableId;
use no_mistakes_core::codebase::dependencies::graph::ResolvedCallSite;
use no_mistakes_core::codebase::rules::path_filter::RulePathFilter;
use no_mistakes_core::fx::{FxHashMap, FxHashSet};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::PathBuf;

/// What one table call picks from a parameter, on the way up to its callers.
struct Climb {
    call: usize,
    passed: Passed,
    /// The helpers between the caller and the table call.
    path: Vec<String>,
    repeated: bool,
}

type Callers<'a> = FxHashMap<(PathBuf, CallableId), Vec<&'a ResolvedCallSite>>;

/// What decides whether a call that passes a table is reported.
pub(in super::super::super) struct Receivers<'s, 'a> {
    pub scope: &'s TableScope<'a>,
    pub params: &'s EffectParamIndex<'a>,
    pub sinks: CallbackSinks<'a>,
    pub filter: &'s RulePathFilter,
}

impl<'a> Receivers<'_, 'a> {
    pub(in super::super::super) fn candidates(
        &self,
        calls: &TableCalls<'a>,
        received: Vec<(usize, Vec<Passed>)>,
    ) -> Vec<CallbackArgCandidate<'a>> {
        let mut found: Vec<CallbackArgCandidate<'a>> = Vec::new();
        if received.is_empty() {
            return found;
        }
        let callers = self.callers();
        let mut places = FxHashMap::default();
        let mut seen = FxHashSet::default();
        let mut pending: VecDeque<_> = received
            .into_iter()
            .flat_map(|(call, all)| all.into_iter().map(move |passed| (call, passed)))
            .map(|(call, passed)| Climb {
                call,
                passed,
                path: Vec::new(),
                repeated: false,
            })
            .collect();
        while let Some(climb) = pending.pop_front() {
            if !seen.insert((climb.call, climb.passed.clone(), climb.repeated)) {
                continue;
            }
            let target = (climb.passed.file.clone(), climb.passed.owner);
            for &site in callers.get(&target).into_iter().flatten() {
                let Some((choices, unread)) = self.judge_site(site, &climb.passed) else {
                    continue;
                };
                let repeated = climb.repeated || self.repeats(site, climb.passed.owner);
                pending.extend(choices.passed.into_iter().map(|passed| {
                    let mut path = climb.path.clone();
                    path.insert(0, site.source_callee.to_string());
                    Climb {
                        call: climb.call,
                        passed,
                        path,
                        repeated,
                    }
                }));
                let known = ArgOutcome {
                    arg_nodes: choices.nodes,
                    direct_sink: choices.sink.map(|name| (name, false)),
                    // `users.find(filters[kind])` can be a repository method.
                    unresolved: unread && !calls[climb.call].1.possible_data,
                };
                if !(known.has_targets() || known.unresolved) || !self.filter.is_match(&site.file) {
                    continue;
                }
                let place = (std::ptr::from_ref(site), climb.call, climb.repeated);
                if let Some(&at) = places.get(&place) {
                    let same: &mut CallbackArgCandidate<'_> = &mut found[at];
                    same.known.merge(known);
                    continue;
                }
                places.insert(place, found.len());
                let route = Route {
                    origin: Some(self.params.shared.direct_params.len() + climb.call),
                    repeated: climb.repeated,
                };
                found.push(CallbackArgCandidate {
                    site,
                    known,
                    callee_parameter: false,
                    incomplete: ArgOutcome::default(),
                    routes: BTreeMap::from([(route, climb.path.clone())]),
                    repeated: self.params.repetition.repeated(site),
                    uncertain: self.params.repetition.uncertain(site),
                });
            }
        }
        found
    }

    fn callers(&self) -> Callers<'a> {
        let mut callers = Callers::default();
        let TableScope {
            graph,
            facts,
            effect,
            excluded,
            ..
        } = *self.scope;
        for site in graph.resolved_call_sites() {
            if skips(site, effect, excluded) {
                continue;
            }
            let mut targets: Vec<_> = site
                .target_nodes()
                .filter(|node| excluded.binary_search(node).is_err())
                .filter_map(|node| node_callable_key(facts, node))
                .collect();
            targets.sort();
            targets.dedup();
            for target in targets {
                callers.entry(target).or_default().push(site);
            }
        }
        callers
    }

    /// The call runs in a loop of its own function, or that function does.
    fn repeats(&self, site: &ResolvedCallSite, owner: CallableId) -> bool {
        let repetition = &self.params.repetition;
        let eager = self.params.shared.file_eager.get(site.file.as_ref());
        let roots = repetition.roots(&site.file);
        let within =
            |caller| repetition_within(&site.file, caller, owner, eager, &BTreeSet::new(), roots);
        repetition.direct(site) || within(site.caller_id) == Some(true)
    }
}

use super::*;
use crate::codebase::dependencies::graph::{AssertionInput, ForwardedAssertionSite};

type Bindings<'a> = Vec<(usize, &'a AssertionInput)>;

#[derive(Default, Clone, PartialEq, Eq, Hash)]
pub(super) struct EntryKey<'a> {
    projections: &'a [ForwardedAssertionSite],
    defaults: &'a [(usize, bool)],
    supplied: Bindings<'a>,
    caller: Bindings<'a>,
}

#[derive(Default, Clone)]
pub(in super::super) struct Entry<'a> {
    key: EntryKey<'a>,
}

impl<'a> Entry<'a> {
    pub(super) fn reaches_runner_table(&self, cx: &Context<'_, '_>, target: &NodeId) -> bool {
        let table_paths = cx.table_paths;
        if table_paths.contains(target) || cx.sites.get(target).is_some_and(|sites| {
            sites.iter().any(|site| {
                table_paths::executes_default(site, cx.facts, self.key.defaults, cx.options)
                    && site.target_nodes().any(|node| table_paths.contains(node))
            })
        }) {
            return true;
        }
        // A callback supplied by this caller can reach a table even when
        // other callers prevent a canonical edge from the shared helper.
        self.key.projections.iter().any(|projection| {
            projection.table_members.as_ref().is_some_and(|members| !members.is_empty())
                || projection
                    .site
                    .target_nodes()
                    .any(|target| table_paths.contains(target))
                || cx.contracts.iter().any(|contract| {
                    contract.from == *target
                        && contract.via.matches(&projection.site)
                        && table_paths.contains(&contract.to)
                })
        })
    }

    pub(in super::super) fn root(projections: &'a [ForwardedAssertionSite]) -> Self {
        Self {
            key: EntryKey { projections, ..EntryKey::default() },
        }
    }

    pub(in super::super) fn projection(
        &self,
        cx: &Context<'a, '_>,
        site: &ResolvedCallSite,
        projections: &ProjectionIndex<'a>,
        out: &mut Outcome,
    ) -> Option<(&'a ForwardedAssertionSite, bool)> {
        let projected = projections.get(&occurrence(site)).copied();
        let Some(projected) = projected else {
            return cx.graph.assertion_parameter_invocation(site).map(|projected| (projected, false));
        };
        let input = projected
            .canonical_parameter
            .and_then(|slot| binding(&self.key.caller, slot));
        if let Some(AssertionInput::Failed(sources)) = input {
            for source in sources {
                out.record_source_failure(source, cx.facts);
            }
        }
        Some((projected, input.is_some_and(|input| input.proves(site))))
    }

    pub(in super::super) fn index_projections(&self) -> ProjectionIndex<'a> {
        self.key.projections.iter().map(|projection| (occurrence(&projection.site), projection)).collect()
    }

    pub(in super::super) fn for_call(
        &self,
        graph: &'a DepGraph,
        site: &'a ResolvedCallSite,
    ) -> Self {
        if crate::codebase::dependencies::graph::is_constructor_bridge(
            site.invocation,
            &site.source_callee,
        ) {
            return self.clone();
        }
        let projections = graph.forwarded_assertion_sites(site);
        let mut supplied: Bindings<'a> = graph
            .assertion_inputs(site)
            .iter()
            .filter_map(|(slot, input)| {
                let value = match input {
                    AssertionInput::Parameter(parameter) => {
                        binding(&self.key.supplied, *parameter)?
                    }
                    callable => callable,
                };
                Some((*slot, value))
            })
            .collect();
        supplied.sort_unstable_by_key(|(slot, _)| *slot);
        let caller = if projections
            .iter()
            .any(|projection| projection.canonical_parameter.is_some())
        {
            self.key.supplied.clone()
        } else {
            Vec::new()
        };
        Self {
            key: EntryKey {
                projections,
                defaults: graph.assertion_defaults(site),
                supplied,
                caller,
            },
        }
    }

    pub(super) fn key(&self) -> EntryKey<'a> {
        self.key.clone()
    }
}

type Occurrence<'a> = (
    &'a Path,
    Option<crate::codebase::dependencies::extract::CallableId>,
    u32,
    crate::codebase::dependencies::extract::InvocationKind,
    &'a str,
);

pub(in super::super) type ProjectionIndex<'a> = FxHashMap<Occurrence<'a>, &'a ForwardedAssertionSite>;

fn occurrence(site: &ResolvedCallSite) -> Occurrence<'_> {
    (&site.file, site.caller_id, site.offset, site.invocation, &site.source_callee)
}

fn binding<'a>(bindings: &Bindings<'a>, slot: usize) -> Option<&'a AssertionInput> {
    bindings
        .iter()
        .find_map(|(index, value)| (*index == slot).then_some(*value))
}

pub(in super::super) fn handle_conditional_dispatch(
    entry: &Entry<'_>,
    cx: &Context<'_, '_>,
    node_sites: &[&ResolvedCallSite],
    site: &ResolvedCallSite,
    out: &mut Outcome,
) -> bool {
    let Some(facts) = cx.facts.get_ts_facts(&site.file) else { return true };
    if !site.in_conditional_parameters(facts) {
        return site.caller_id.is_some_and(|id| facts.value_flow.generator_callables.contains(&id));
    }
    if let Some(runs) = site.initializer_execution(facts, entry.key.defaults) {
        return !runs;
    }
    // A required runner entry only carries projections whose bound and
    // dispatch arguments proved that this exact parameter call executes.
    if entry.key.projections.iter().any(|p| occurrence(&p.site) == occurrence(site)) {
        return false;
    }
    for failed in cx.graph.failed_call_sources(site) {
        out.record_source_failure(failed, cx.facts);
    }
    let inert = !cx.options.assertions.iter().any(|assertion| assertion.matches(site))
        && builtins::classify(site, node_sites, cx.calls, cx.facts).is_some_and(|callbacks| {
            callbacks.executed.is_empty() && callbacks.unresolved.is_empty()
        });
    if !inert {
        out.dispatch(site, "parameter initialization executes conditionally");
    }
    true
}

pub(in super::super) fn model_contracts<'c>(
    cx: &Context<'c, '_>,
    node: &NodeId,
    site: &ResolvedCallSite,
    out: &mut Outcome,
) -> Vec<&'c ownership::Contract> {
    let modeled = cx
        .contracts
        .iter()
        .filter(|contract| contract.from == *node && contract.via.matches(site))
        .collect::<Vec<_>>();
    for contract in &modeled {
        let file = contract.to.as_file().expect("callable file");
        if unavailable(file, cx.facts) {
            out.record_source_failure(file, cx.facts);
        }
        if generator(&contract.to, cx.facts) {
            out.causes
                .insert(uncertainty::Cause::Generator(contract.to.clone()));
        }
    }
    modeled
}

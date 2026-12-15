use super::{Context, NodeId, ResolvedCallSite, Outcome, DepGraph, Path, FxHashMap};
use crate::codebase::dependencies::graph::{
    AssertionInput, AssertionMember, ForwardedAssertionSite, ForwardedTableInput,
};

type Bindings<'a> = Vec<(usize, &'a AssertionInput)>;

#[derive(Default, Clone, PartialEq, Eq, Hash)]
pub(in super::super) struct EntryKey<'a> {
    projections: &'a [ForwardedAssertionSite],
    defaults: &'a [(usize, bool)],
    supplied: Bindings<'a>,
    caller: Bindings<'a>,
}

#[derive(Default, Clone, PartialEq, Eq)]
pub(in super::super) struct Entry<'a> {
    key: EntryKey<'a>,
}

pub(in super::super) enum Projection<'a> {
    Direct(&'a ForwardedAssertionSite),
    Supplied {
        call: &'a ForwardedAssertionSite,
        supplied: &'a ForwardedAssertionSite,
    },
    SuppliedTable {
        call: &'a ForwardedAssertionSite,
        table: &'a ForwardedTableInput,
    },
    Proven,
}

impl<'a> Entry<'a> {
    pub(super) fn reaches_runner_table(&self, cx: &Context<'_, '_>, target: &NodeId) -> bool {
        let table_paths = cx.table_paths;
        if table_paths.selected(target, self.key.defaults) {
            return true;
        }
        let check = |projection: &ForwardedAssertionSite, check_contracts: bool| {
            projection.table_members.as_ref().is_some_and(|members| !members.is_empty())
                || projection.site.target_nodes().any(|target| table_paths.contains(target))
                || (check_contracts
                    && cx.contracts.iter().any(|contract| {
                        contract.from == *target
                            && contract.via.matches(&projection.site)
                            && table_paths.contains(&contract.to)
                    }))
        };
        let input_reaches = |input: &AssertionInput, check_contracts: bool| match input {
            AssertionInput::Table(table) => table.has_members(),
            AssertionInput::Callable(p) => check(p, check_contracts),
            _ => false,
        };
        // A callback or table supplied by this caller can reach a table even
        // when other callers prevent a canonical edge from the shared helper.
        self.key.projections.iter().any(|p| check(p, true))
            || self.key.caller.iter().any(|(_, i)| input_reaches(i, true))
            || self.key.supplied.iter().any(|(_, i)| input_reaches(i, false))
    }

    pub(super) fn member(member: &'a AssertionMember) -> Self {
        Self {
            key: EntryKey {
                projections: &member.projections,
                defaults: &member.defaults,
                ..EntryKey::default()
            },
        }
    }

    pub(in super::super) fn projection(
        &self,
        cx: &Context<'a, '_>,
        site: &ResolvedCallSite,
        projections: &ProjectionIndex<'a>,
        out: &mut Outcome,
    ) -> Option<Projection<'a>> {
        let projected = projections.get(&occurrence(site)).copied();
        let Some(projected) = projected else {
            return cx.graph.assertion_parameter_invocation(site).map(Projection::Direct);
        };
        let input = projected
            .canonical_parameter
            .and_then(|slot| binding(&self.key.caller, slot));
        match input {
            Some(AssertionInput::Failed(sources)) => {
                for source in sources {
                    out.record_source_failure(source, cx.facts);
                }
                Some(Projection::Direct(projected))
            }
            Some(AssertionInput::Callable(supplied)) => {
                if supplied.proves(site) {
                    Some(Projection::Proven)
                } else {
                    Some(Projection::Supplied { call: projected, supplied })
                }
            }
            Some(AssertionInput::Table(table)) => {
                Some(Projection::SuppliedTable { call: projected, table })
            }
            _ => Some(Projection::Direct(projected)),
        }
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

    pub(super) fn defaults(&self) -> &'a [(usize, bool)] {
        self.key.defaults
    }

    pub(in super::super) fn key(&self) -> EntryKey<'a> {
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

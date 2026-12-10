use super::*;
use crate::codebase::dependencies::graph::{AssertionInput, ForwardedAssertionSite};

type Bindings<'a> = Vec<(usize, &'a AssertionInput)>;

#[derive(Default, Clone, PartialEq, Eq, Hash)]
pub(super) struct EntryKey<'a> {
    position: Option<(&'a Path, u32)>,
    supplied: Bindings<'a>,
    caller: Bindings<'a>,
}

#[derive(Default)]
pub(in super::super) struct Entry<'a> {
    projections: &'a [ForwardedAssertionSite],
    key: EntryKey<'a>,
    root: bool,
}

impl<'a> Entry<'a> {
    pub(in super::super) fn root(projections: &'a [ForwardedAssertionSite]) -> Self {
        Self {
            projections,
            root: true,
            ..Self::default()
        }
    }

    pub(in super::super) fn projection(
        &self,
        graph: &'a DepGraph,
        site: &ResolvedCallSite,
    ) -> Option<&'a ForwardedAssertionSite> {
        let projected = self.projections.iter().find(|projected| {
            projected.site.file == site.file
                && projected.site.caller_id == site.caller_id
                && projected.site.offset == site.offset
                && projected.site.source_callee == site.source_callee
        });
        if self.root {
            return projected.or_else(|| graph.assertion_parameter_invocation(site));
        }
        let projected = projected?;
        let proven = projected
            .canonical_parameter
            .and_then(|slot| binding(&self.key.caller, slot))
            .is_some_and(|input| input.proves(site));
        (!proven).then_some(projected)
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
            return Self {
                key: EntryKey {
                    supplied: self.key.supplied.clone(),
                    ..EntryKey::default()
                },
                ..Self::default()
            };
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
            projections,
            root: false,
            key: EntryKey {
                position: (!projections.is_empty()).then_some((site.file.as_path(), site.offset)),
                supplied,
                caller,
            },
        }
    }

    pub(super) fn key(&self) -> EntryKey<'a> {
        self.key.clone()
    }
}

fn binding<'a>(bindings: &Bindings<'a>, slot: usize) -> Option<&'a AssertionInput> {
    bindings
        .iter()
        .find_map(|(index, value)| (*index == slot).then_some(*value))
}

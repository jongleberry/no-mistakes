use super::super::super::checker::{Coverage, TimingGaps};
use super::super::super::{ast, reachable, runtime::Runtime};
use super::loader_uses;
use no_mistakes_core::codebase::dependencies::graph::DepGraph;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub(super) struct Request<'a> {
    pub(super) facts: &'a ast::TestFacts,
    pub(super) file: &'a Path,
    pub(super) runtime: Runtime<'a>,
    pub(super) graph: &'a DepGraph,
    pub(super) shared: &'a no_mistakes_core::codebase::check_facts::CheckFactMap,
    pub(super) visible_files: &'a no_mistakes_core::fx::PathSet,
    pub(super) mocks: &'a HashSet<PathBuf>,
    pub(super) possible: &'a HashSet<PathBuf>,
    pub(super) gaps: TimingGaps,
    pub(super) loader_uses: &'a [loader_uses::LoaderUse],
    pub(super) resolve: &'a dyn Fn(&[String], &Path) -> HashSet<PathBuf>,
}

pub(super) fn prepare(request: Request<'_>) -> reachable::Delayed {
    let facts = request.facts;
    let coverage = |offsets: &[Vec<u32>]| {
        if facts.bun.registrations.is_empty() && request.mocks == request.possible {
            return None;
        }
        let active = |offset: &[u32], maybe| {
            facts.bun.covered(offset, maybe, |names| {
                (request.resolve)(names, request.file)
            })
        };
        Coverage::for_uses(request.mocks, request.possible, offsets, active)
    };
    let mut delayed = reachable::Delayed {
        common: coverage(&[vec![u32::MAX]]),
        eager: coverage(&[]),
        gaps: request.gaps.clone(),
        track_loaders: facts.bun.imported,
        ..Default::default()
    };
    if !delayed.track_loaders && delayed.common.is_none() {
        return delayed;
    }
    let uses = loader_uses::collect(
        request.graph,
        request.runtime,
        request.visible_files,
        request.file,
        request.mocks,
        &facts.bun.uses,
    );
    for (loader, offsets) in uses.coverage {
        let active = coverage(&offsets);
        delayed.by_loader.insert(
            loader,
            reachable::LoaderCoverage {
                coverage: active,
                invoked: false,
            },
        );
    }
    let mut calls = request.loader_uses.to_vec();
    calls.extend(loader_uses::test_file(request.file, facts));
    for loader in loader_uses::invocations(
        request.graph,
        request.shared,
        request.visible_files,
        request.mocks,
        &calls,
    ) {
        delayed
            .by_loader
            .entry(loader)
            .and_modify(|loader| loader.invoked = true)
            .or_insert(reachable::LoaderCoverage {
                coverage: None,
                invoked: true,
            });
    }
    let initialized = super::initializers::collect(
        request.graph,
        request.shared,
        request.visible_files,
        request.mocks,
        &calls,
    );
    uses_initialized(&request, &mut delayed, coverage, initialized);
    delayed
}

fn uses_initialized(
    request: &Request<'_>,
    delayed: &mut reachable::Delayed,
    coverage: impl Fn(&[Vec<u32>]) -> Option<Coverage>,
    initialized: std::collections::HashMap<PathBuf, bool>,
) {
    for (loader, timing_uncertain) in initialized {
        let active = if timing_uncertain {
            let mut optimistic = request.possible.clone();
            let names = request
                .facts
                .bun
                .registrations
                .iter()
                .filter_map(|registration| registration.name.clone())
                .collect::<Vec<_>>();
            optimistic.extend((request.resolve)(&names, request.file));
            Some(Coverage::uncertain_timing(request.mocks, &optimistic))
        } else {
            coverage(&[])
        };
        match delayed.by_loader.entry(loader) {
            std::collections::hash_map::Entry::Occupied(mut entry) => {
                let loader = entry.get_mut();
                // Every path must be covered. An uncertain initializer cannot
                // rescue a call known to precede registration.
                let mut active = active;
                if let (Some(initial), Some(calls)) = (&mut active, &loader.coverage) {
                    initial.intersect(calls);
                }
                loader.coverage = active;
                loader.invoked = true;
            }
            std::collections::hash_map::Entry::Vacant(entry) => {
                entry.insert(reachable::LoaderCoverage {
                    coverage: active,
                    invoked: true,
                });
            }
        }
    }
}

use super::super::super::checker::{Coverage, TimingGaps};
use super::super::super::{ast, reachable};
use super::loader_uses;
use no_mistakes_core::codebase::dependencies::graph::DepGraph;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub(super) struct Request<'a> {
    pub(super) facts: &'a ast::TestFacts,
    pub(super) file: &'a Path,
    pub(super) graph: &'a DepGraph,
    pub(super) shared: &'a no_mistakes_core::codebase::check_facts::CheckFactMap,
    pub(super) visible_files: &'a no_mistakes_core::fx::PathSet,
    pub(super) mocks: &'a HashSet<PathBuf>,
    pub(super) setup: &'a super::registrations::Registrations,
    pub(super) gaps: TimingGaps,
    pub(super) loader_uses: &'a [loader_uses::LoaderUse],
    pub(super) resolve: &'a dyn Fn(&[String], &Path) -> HashSet<PathBuf>,
}

pub(super) fn prepare(request: Request<'_>) -> reachable::Delayed {
    let facts = request.facts;
    let coverage = |offsets: &[Vec<u32>]| {
        request.setup.coverage(facts, offsets, |names| {
            (request.resolve)(names, request.file)
        })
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
    let mut calls = request.loader_uses.to_vec();
    calls.extend(loader_uses::test_file(request.file, facts));
    let uses = super::initializers::collect(
        request.graph,
        request.shared,
        request.visible_files,
        request.mocks,
        &calls,
    );
    for (load, sites) in uses {
        let mut active = (!sites.positions.is_empty())
            .then(|| coverage(&sites.positions))
            .flatten();
        for (source, uncertain) in sites.initializers {
            let mut initial = request
                .setup
                .before
                .get(&source)
                .cloned()
                .or_else(|| delayed.eager.clone())
                .unwrap_or_else(|| Coverage::uncertain_timing(request.mocks, Some(request.mocks)));
            if uncertain {
                initial.possible = optimistic(&request);
            }
            if let Some(calls) = &active {
                initial.intersect(calls);
            }
            active = Some(initial);
        }
        delayed.by_loader.insert(load, active);
    }
    delayed
}

fn optimistic(request: &Request<'_>) -> Option<HashSet<PathBuf>> {
    let mut paths = request.setup.possible.clone()?;
    let names = request
        .facts
        .bun
        .registrations
        .iter()
        .filter_map(|registration| registration.name.clone())
        .collect::<Vec<_>>();
    paths.extend((request.resolve)(&names, request.file));
    Some(paths)
}

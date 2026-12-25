//! Evaluates a batch of specs while sharing module caches, star-export routing,
//! and pre-settled Phase-1 evaluator prefixes for commonly shared modules.

use super::shared::SharedModules;
use super::shared_prefix::direct_imports;
use super::{Evaluator, NavigationModules, Navigations};
use no_mistakes_ts_facts::fx::{fx_map, FxHashMap, FxHashSet};
use rayon::prelude::*;
use std::path::PathBuf;

const MAX_SHARED_PREFIX_MODULES: usize = 32;

/// Follow each spec in `specs`, sharing module facts, resolution, star-export
/// routing, and Phase-1 settled prefixes for modules shared across specs.
pub fn evaluate_specs(
    specs: &[PathBuf],
    modules: &(dyn NavigationModules + Sync),
) -> Vec<Navigations> {
    if specs.len() <= 1 {
        return specs
            .iter()
            .map(|spec| super::evaluate(spec, modules))
            .collect();
    }
    let spec_set: FxHashSet<PathBuf> = specs.iter().cloned().collect();
    let shared = SharedModules::new(modules, spec_set);
    let spec_prefixes = SharedPrefixPlan::build(specs, &shared);
    let (base_cache, spec_keys, built_modules) = build_shared_bases(&spec_prefixes, &shared);
    no_mistakes_ts_facts::hooks::record_work("playwright.navigation_shared_modules", built_modules);
    let base_hits = spec_keys.iter().filter(|prefix| !prefix.is_empty()).count() as u64;
    no_mistakes_ts_facts::hooks::record_work("playwright.navigation_base_hits", base_hits);
    specs
        .par_iter()
        .zip(spec_keys.par_iter())
        .map(|(spec, prefix)| {
            let mut evaluator = base_cache[prefix].clone();
            if evaluator.load(spec.clone()).is_some() {
                evaluator.run_all_phases();
            }
            evaluator.navigations()
        })
        .collect()
}

/// Only materialize trie prefixes shared by at least 2 specs so single-spec
/// suffixes never build or clone wasted intermediate bases.
fn build_shared_bases<'m>(
    spec_prefixes: &[Vec<PathBuf>],
    shared: &'m SharedModules<'m>,
) -> (
    FxHashMap<Vec<PathBuf>, Evaluator<'m>>,
    Vec<Vec<PathBuf>>,
    u64,
) {
    let mut counts: FxHashMap<&[PathBuf], usize> = fx_map();
    for prefix in spec_prefixes {
        for len in 1..=prefix.len() {
            *counts.entry(&prefix[..len]).or_default() += 1;
        }
    }
    let mut to_build: Vec<&[PathBuf]> = counts
        .into_iter()
        .filter_map(|(prefix, count)| (count >= 2).then_some(prefix))
        .collect();
    to_build.sort_by(|a, b| a.len().cmp(&b.len()).then_with(|| a.cmp(b)));

    let mut base_cache: FxHashMap<Vec<PathBuf>, Evaluator<'m>> = fx_map();
    let mut root_base = Evaluator::new(shared, Some(shared));
    root_base.freeze();
    base_cache.insert(Vec::new(), root_base);

    let mut built_modules = 0u64;
    for prefix in to_build {
        let mut next = base_cache[&prefix[..prefix.len() - 1]].clone();
        next.load(prefix[prefix.len() - 1].clone());
        next.settle();
        next.freeze();
        base_cache.insert(prefix.to_vec(), next);
        built_modules += 1;
    }
    let spec_keys = spec_prefixes
        .iter()
        .map(|prefix| {
            let len = (1..=prefix.len())
                .rev()
                .find(|&len| base_cache.contains_key(&prefix[..len]))
                .unwrap_or(0);
            prefix[..len].to_vec()
        })
        .collect();
    (base_cache, spec_keys, built_modules)
}

struct SharedPrefixPlan;

impl SharedPrefixPlan {
    fn build(specs: &[PathBuf], shared: &SharedModules<'_>) -> Vec<Vec<PathBuf>> {
        let per_spec: Vec<(FxHashSet<PathBuf>, FxHashSet<PathBuf>)> = specs
            .par_iter()
            .map(|spec| direct_imports(spec, shared))
            .collect();
        let mut counts: FxHashMap<PathBuf, usize> = fx_map();
        for (guaranteed, other) in &per_spec {
            for module in guaranteed.iter().chain(other.iter()) {
                *counts.entry(module.clone()).or_default() += 1;
            }
        }
        let mut ranked: Vec<_> = counts.into_iter().filter(|(_, n)| *n >= 2).collect();
        ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        ranked.truncate(MAX_SHARED_PREFIX_MODULES);
        let summaries: Vec<_> = ranked
            .par_iter()
            .map(|(path, _)| shared.summary(path))
            .collect();
        let eligible: FxHashMap<PathBuf, (usize, bool)> = ranked
            .into_iter()
            .zip(summaries)
            .enumerate()
            .filter_map(|(rank, ((path, _), summary))| {
                (!summary.reaches_spec).then_some((path, (rank, summary.is_inert)))
            })
            .collect();
        per_spec
            .into_iter()
            .map(|(guaranteed, other)| {
                let mut selected: Vec<_> = guaranteed
                    .iter()
                    .filter_map(|p| eligible.get(p).map(|&(rank, _)| (rank, p.clone())))
                    .chain(other.iter().filter_map(|p| {
                        eligible
                            .get(p)
                            .filter(|&&(_, is_inert)| is_inert)
                            .map(|&(rank, _)| (rank, p.clone()))
                    }))
                    .collect();
                selected.sort_by_key(|(rank, _)| *rank);
                selected.into_iter().map(|(_, path)| path).collect()
            })
            .collect()
    }
}

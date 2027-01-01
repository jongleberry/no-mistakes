//! A const object of functions reached only through a member call.
#[path = "registry_alias.rs"]
mod alias;
#[path = "registry_home.rs"]
mod home;
#[path = "registry_resolve.rs"]
mod resolve;

use super::config::Enumerator;
use super::owned::path_provenance;
use no_mistakes_core::codebase::dependencies::extract::InvocationKind;
use no_mistakes_core::codebase::dependencies::graph::{DepGraph, ResolvedCallSite, TsFactLookup};
use no_mistakes_core::codebase::ts_source::module_facts::arguments::is_name;
use no_mistakes_core::fx::PathSet;
use no_mistakes_core::perf_trace::trace;
use std::cell::OnceCell;
use std::path::PathBuf;

pub(super) struct Candidates<'a> {
    entries: Vec<Candidate<'a>>,
}

struct Candidate<'a> {
    index: usize,
    site: &'a ResolvedCallSite,
    object: String,
    key: Option<String>,
    label: String,
}

pub(super) fn collect_candidates<'a>(
    graph: &'a DepGraph,
    facts: &dyn TsFactLookup,
) -> Candidates<'a> {
    let entries = graph
        .resolved_call_sites()
        .iter()
        .enumerate()
        .filter_map(|(index, site)| {
            if site.invocation != InvocationKind::Call || site.target_node.is_some() {
                return None;
            }
            dispatch(facts, site).map(|(object, key, label)| Candidate {
                index,
                site,
                object,
                key,
                label,
            })
        })
        .collect();
    Candidates { entries }
}

#[expect(
    clippy::too_many_arguments,
    reason = "shared live-scan inputs and compute-once indexes, passed once"
)]
pub(super) fn apply<'a>(
    graph: &'a DepGraph,
    facts: &dyn TsFactLookup,
    scope: &mut super::reachable::Scope,
    active: &mut super::sources::Active<'_>,
    enumerators: &[Enumerator],
    resolution: &super::Resolution<'_>,
    graph_files: &[PathBuf],
    candidates: &std::sync::OnceLock<Candidates<'a>>,
    scan_index: &std::sync::OnceLock<alias::ScanIndex>,
) -> Vec<(&'a ResolvedCallSite, String)> {
    let candidates = candidates.get_or_init(|| collect_candidates(graph, facts));
    let reach = OnceCell::new();
    let files = OnceCell::new();
    let locate = OnceCell::new();
    let mut reached = Vec::new();
    let mut unresolved = Vec::new();
    for candidate in &candidates.entries {
        if !active.selected(candidate.index) {
            continue;
        }
        let site = candidate.site;
        let callers = active.callers(graph.resolved_call_sites());
        let locate = locate.get_or_init(|| {
            let files = files.get_or_init(|| graph_files.iter().cloned().collect::<PathSet>());
            home::Locate {
                graph,
                facts,
                resolution,
                visible: files,
                resolver: resolve::RegistryResolver::prepare(resolution, files),
            }
        });
        let resolved = candidate
            .key
            .as_deref()
            .and_then(|key| alias::function_node(locate, site, &candidate.object, key, callers));
        if let Some(node) = resolved {
            reached.push(node);
            continue;
        }
        if candidate.key.is_none() {
            let scan_index = scan_index.get_or_init(|| {
                trace("test-no-live-repository-scan.registry.scan-index", || {
                    alias::ScanIndex::new(graph, enumerators)
                })
            });
            let reach = reach.get_or_init(|| alias::Reach::new(graph, scan_index));
            if alias::registry_scans(locate, reach, site, &candidate.object, callers) {
                unresolved.push((site, candidate.label.clone()));
            }
        }
    }
    if !reached.is_empty() {
        let extra = scope.calls.sources(graph, &reached);
        active.extend(&extra);
        scope.sources.extend(extra);
    }
    unresolved
}

/// `object.member`, or a computed call recorded while the file was parsed.
fn dispatch(
    facts: &dyn TsFactLookup,
    site: &ResolvedCallSite,
) -> Option<(String, Option<String>, String)> {
    if let Some((object, key)) = static_member(&site.source_callee) {
        return Some((object, key, String::new()));
    }
    let provenance = path_provenance(facts.get_ts_facts(&site.file)?)?;
    provenance
        .registry_dispatches
        .iter()
        .find(|dispatch| dispatch.0 == site.offset)
        .map(|dispatch| (dispatch.1.clone(), dispatch.2.clone(), dispatch.3.clone()))
}

fn static_member(callee: &str) -> Option<(String, Option<String>)> {
    let (object, key) = callee.split_once('.')?;
    (is_name(object) && is_name(key)).then(|| (object.to_string(), Some(key.to_string())))
}

#[cfg(test)]
#[path = "registry_coverage_tests.rs"]
mod coverage_tests;

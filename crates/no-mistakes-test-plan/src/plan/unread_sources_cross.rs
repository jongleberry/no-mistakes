use super::to_warnings;
use globset::{Glob, GlobSet, GlobSetBuilder};
use no_mistakes_core::codebase::dependencies::graph::{DepGraph, NodeId};
use no_mistakes_core::codebase::lang_frontends::source_text::SourceLanguage;
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_core::tests::prepared_plan::{
    javascript_dependency_framework, PreparedTestPlanRequest,
};
use no_mistakes_core::tests::{PlanArgs, TestFramework, TestPlan, Warning};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

/// Warn in JS/TS, Swift, and .NET plans when an unreadable backend or queue
/// source could connect the changed files to an unselected test.
pub(super) fn warnings(
    args: &PlanArgs,
    prepared: &PreparedTestPlanRequest,
    plan: &TestPlan,
    framework: TestFramework,
) -> Vec<Warning> {
    if !prepared.graph_is_initialized()
        || plan.groups.last().is_some_and(|group| group.remaining == 0)
    {
        return Vec::new();
    }
    let sources = prepared.source_store();
    if sources.unread_sources(|_, _| true).is_empty() {
        return Vec::new();
    }
    let graph = prepared.graph().expect("initialized plan graph");
    let bridges = CrossBridges::for_framework(prepared, graph, framework);
    let roots = changed_roots(args, prepared);
    let unread = if args.direct_test_owner {
        sources.unread_sources(|path, lang| {
            roots.contains(path) && lang != SourceLanguage::Queue && bridges.allows(lang)
        })
    } else {
        reachable_unread(&bridges, graph, prepared, framework, roots, sources)
    };
    to_warnings(&prepared.root, unread, &plan.warnings)
}

struct CrossBridges {
    is_js: bool,
    http_or_route: bool,
    worker_set: Option<GlobSet>,
    queues_reach_framework: bool,
    spawned_langs: HashSet<SourceLanguage>,
}

impl CrossBridges {
    fn for_framework(
        prepared: &PreparedTestPlanRequest,
        graph: &DepGraph,
        framework: TestFramework,
    ) -> Self {
        let root = &prepared.root;
        let is_js = javascript_dependency_framework(Some(framework));
        let graph_config = prepared.prepared_graph_config();
        let http_or_route = match framework {
            TestFramework::Swift => prepared
                .swift_facts()
                .is_some_and(|facts| facts.files.values().any(|f| !f.http_call_facts.is_empty())),
            TestFramework::Dotnet => prepared.dotnet_facts().is_some_and(|facts| {
                facts
                    .files
                    .values()
                    .any(|f| !f.http_calls.is_empty() || !f.http_call_facts.is_empty())
            }),
            _ => graph_config.ts_reads_native_routes(),
        };
        let (enqueue_set, worker_set) = match graph_config.queue_link_globs() {
            Some((enqueues, workers)) => (compile_globs(enqueues), compile_globs(workers)),
            None => (None, None),
        };
        let spawned_langs: HashSet<SourceLanguage> = if is_js {
            graph
                .spawned_files()
                .filter_map(path_source_language)
                .collect()
        } else {
            HashSet::new()
        };
        let queues_reach_framework = enqueue_set.as_ref().is_some_and(|enqueues| {
            prepared.root_visible_paths().iter().any(|path| {
                matches_rel(root, path, enqueues)
                    && (is_framework_file(framework, path)
                        || path_source_language(path).is_some_and(|lang| {
                            (http_or_route && lang != SourceLanguage::Dart)
                                || spawned_langs.contains(&lang)
                        }))
            })
        });
        Self {
            is_js,
            http_or_route,
            worker_set,
            queues_reach_framework,
            spawned_langs,
        }
    }

    fn allows(&self, lang: SourceLanguage) -> bool {
        match lang {
            SourceLanguage::Queue => self.queues_reach_framework,
            SourceLanguage::Dart => {
                self.queues_reach_framework || self.spawned_langs.contains(&lang)
            }
            _ => {
                self.http_or_route
                    || self.queues_reach_framework
                    || self.spawned_langs.contains(&lang)
            }
        }
    }
}

fn changed_roots(args: &PlanArgs, prepared: &PreparedTestPlanRequest) -> HashSet<PathBuf> {
    let mut roots: HashSet<PathBuf> = prepared
        .changed_files
        .iter()
        .chain(&prepared.collected.deleted)
        .cloned()
        .collect();
    roots.extend(args.entrypoints.iter().map(|entry| {
        normalize_path(&no_mistakes_core::config::resolve(
            &prepared.root,
            Path::new(entry),
        ))
    }));
    roots
}

fn reachable_unread(
    bridges: &CrossBridges,
    graph: &DepGraph,
    prepared: &PreparedTestPlanRequest,
    framework: TestFramework,
    mut reachable: HashSet<PathBuf>,
    sources: &SourceStore,
) -> BTreeMap<PathBuf, String> {
    let root = &prepared.root;
    let node_roots: Vec<NodeId> = reachable.iter().map(NodeId::file).collect();
    for entry in graph.dependents_of(&node_roots, None, None) {
        if let NodeId::File(path) = entry.node {
            reachable.insert(path.to_path_buf());
        }
    }
    let reachable_langs: HashSet<SourceLanguage> = reachable
        .iter()
        .filter_map(|path| path_source_language(path))
        .collect();
    let reachable_has_worker = bridges
        .worker_set
        .as_ref()
        .is_some_and(|ws| reachable.iter().any(|path| matches_rel(root, path, ws)));
    let graph_config = prepared.prepared_graph_config();
    let reachable_has_ts_route = bridges.is_js
        && bridges.http_or_route
        && graph_config.any_ts_route_file(root, reachable.iter().map(PathBuf::as_path));
    let reachable_has_backend_route = reachable
        .iter()
        .any(|path| graph.is_backend_route_file(path));
    let reachable_has_framework_file = reachable
        .iter()
        .any(|path| is_framework_file(framework, path));
    sources.unread_sources(|path, lang| {
        bridges.allows(lang)
            && (reachable.contains(path)
                || (lang != SourceLanguage::Queue && reachable_langs.contains(&lang))
                || (lang == SourceLanguage::Queue
                    && (reachable_has_worker
                        || path_source_language(path)
                            .is_some_and(|l| reachable_langs.contains(&l))
                        || (is_framework_file(framework, path) && reachable_has_framework_file)))
                || (reachable_has_ts_route
                    && matches!(
                        lang,
                        SourceLanguage::Go | SourceLanguage::Rust | SourceLanguage::Dart
                    ))
                || (reachable_has_backend_route && lang != SourceLanguage::Queue))
    })
}

include!("unread_sources_cross_helpers.rs");

#[cfg(test)]
#[path = "unread_sources_cross_tests.rs"]
mod tests;

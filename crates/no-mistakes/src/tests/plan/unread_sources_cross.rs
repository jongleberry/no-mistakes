use super::to_warnings;
use crate::codebase::lang_frontends::source_text::SourceLanguage;
use crate::tests::prepared_plan::{javascript_dependency_framework, PreparedTestPlanRequest};
use crate::tests::{PlanArgs, TestFramework, TestPlan, Warning};
use globset::{Glob, GlobSet, GlobSetBuilder};
use no_mistakes::codebase::dependencies::graph::NodeId;
use no_mistakes::codebase::ts_resolver::normalize_path;
use std::collections::HashSet;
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
    let queues_reach_framework = enqueue_set.as_ref().is_some_and(|enqueues| {
        prepared.root_visible_paths().iter().any(|path| {
            matches_rel(root, path, enqueues)
                && (is_framework_file(framework, path)
                    || (http_or_route
                        && path_source_language(path).is_some_and(|l| l != SourceLanguage::Dart)))
        })
    });
    let spawned_langs: HashSet<SourceLanguage> = if is_js {
        graph
            .spawned_files()
            .filter_map(path_source_language)
            .collect()
    } else {
        HashSet::new()
    };
    let bridge_allows = |lang: SourceLanguage| match lang {
        SourceLanguage::Queue => queues_reach_framework,
        SourceLanguage::Dart => queues_reach_framework || spawned_langs.contains(&lang),
        _ => http_or_route || queues_reach_framework || spawned_langs.contains(&lang),
    };
    let mut roots: HashSet<PathBuf> = prepared
        .changed_files
        .iter()
        .chain(&prepared.collected.deleted)
        .cloned()
        .collect();
    roots.extend(
        args.entrypoints
            .iter()
            .map(|entry| normalize_path(&crate::config::resolve(root, Path::new(entry)))),
    );
    let unread = if args.direct_test_owner {
        sources.unread_sources(|path, lang| {
            roots.contains(path) && lang != SourceLanguage::Queue && bridge_allows(lang)
        })
    } else {
        let node_roots: Vec<NodeId> = roots.iter().map(NodeId::file).collect();
        let mut reachable = roots;
        for entry in graph.dependents_of(&node_roots, None, None) {
            if let NodeId::File(path) = entry.node {
                reachable.insert(path.to_path_buf());
            }
        }
        let reachable_langs: HashSet<SourceLanguage> = reachable
            .iter()
            .filter_map(|path| path_source_language(path))
            .collect();
        let reachable_has_worker = worker_set
            .as_ref()
            .is_some_and(|ws| reachable.iter().any(|path| matches_rel(root, path, ws)));
        let reachable_has_ts_route = is_js
            && http_or_route
            && reachable
                .iter()
                .any(|path| graph_config.is_ts_route_file(root, path));
        let reachable_has_framework_file = reachable
            .iter()
            .any(|path| is_framework_file(framework, path));
        sources.unread_sources(|path, lang| {
            bridge_allows(lang)
                && (reachable.contains(path)
                    || (lang != SourceLanguage::Queue && reachable_langs.contains(&lang))
                    || (lang == SourceLanguage::Queue
                        && (reachable_has_worker
                            || path_source_language(path)
                                .is_some_and(|l| reachable_langs.contains(&l))
                            || (is_framework_file(framework, path)
                                && reachable_has_framework_file)))
                    || (reachable_has_ts_route
                        && matches!(lang, SourceLanguage::Go | SourceLanguage::Rust)))
        })
    };
    to_warnings(root, unread, &plan.warnings)
}

fn compile_globs(globs: &[String]) -> Option<GlobSet> {
    let mut builder = GlobSetBuilder::new();
    let mut any = false;
    for glob in globs {
        if let Ok(compiled) = Glob::new(glob) {
            builder.add(compiled);
            any = true;
        }
    }
    any.then(|| builder.build().ok()).flatten()
}

fn matches_rel(root: &Path, path: &Path, set: &GlobSet) -> bool {
    set.is_match(path.strip_prefix(root).unwrap_or(path))
}

fn is_framework_file(framework: TestFramework, path: &Path) -> bool {
    let ext = path.extension().and_then(|ext| ext.to_str());
    match framework {
        TestFramework::Swift => ext == Some("swift"),
        TestFramework::Dotnet => ext == Some("cs"),
        _ => matches!(
            ext,
            Some("ts" | "tsx" | "mts" | "cts" | "js" | "jsx" | "mjs" | "cjs")
        ),
    }
}

fn path_source_language(path: &Path) -> Option<SourceLanguage> {
    match path.extension().and_then(|ext| ext.to_str()) {
        Some("py") => Some(SourceLanguage::Python),
        Some("go") => Some(SourceLanguage::Go),
        Some("rs") => Some(SourceLanguage::Rust),
        Some("rb") => Some(SourceLanguage::Ruby),
        Some("php") => Some(SourceLanguage::Php),
        Some("java") => Some(SourceLanguage::Java),
        Some("kt" | "kts") => Some(SourceLanguage::Kotlin),
        Some("ex" | "exs") => Some(SourceLanguage::Elixir),
        Some("dart") => Some(SourceLanguage::Dart),
        _ => match path.file_name().and_then(|name| name.to_str()) {
            Some("go.mod") => Some(SourceLanguage::Go),
            Some("Cargo.toml") => Some(SourceLanguage::Rust),
            Some("composer.json") => Some(SourceLanguage::Php),
            Some("pubspec.yaml") => Some(SourceLanguage::Dart),
            _ => None,
        },
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "unread_sources_cross_tests.rs"]
mod tests;

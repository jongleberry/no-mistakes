//! Resolve native resource facts against the same visible paths as JS resources.
use super::{
    lang_config_from_options, merge_seeded_edges, push_file_edges, AnalysisSession, Edge, EdgeKind,
    EdgeMap, GraphEdgeBuildInputs, LangFileFacts, LangFrontendConfig, PathInterner, SourceStore,
};
use crate::codebase::ts_source::cmp_os_str_paths;
use crate::fx::FxHashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

mod go_embed;

pub(super) fn merge(
    inputs: &GraphEdgeBuildInputs<'_>,
    session: &AnalysisSession,
    sources: &Arc<SourceStore>,
    forward: &mut EdgeMap,
) {
    let Some(options) = inputs.config_options else {
        return;
    };
    if options.go_modules.is_empty() && options.python_packages.is_empty() {
        return;
    }
    // Share the full request's facts. A resource-only query has no reason to
    // parse the other configured languages or emit their unrelated edges.
    let config = if inputs.plan.collects_language_frontends() {
        lang_config_from_options(options)
    } else {
        LangFrontendConfig {
            go_modules: options.go_modules.clone(),
            go_build: options.go_build.clone(),
            python_packages: options.python_packages.clone(),
            ..Default::default()
        }
    };
    let files = inputs.graph_files.all_shared();
    let facts = session.lang_frontend_facts(inputs.root, &files, &config, sources);
    let resources = inputs.graph_files.resource_candidates();
    let mut edges = Vec::new();
    let consumers = facts.go.files.values().chain(facts.python.files.values());
    runtime_edges(consumers, resources, &inputs.interner, &mut edges);
    go_embed::resolve(&facts.go, resources, sources, &inputs.interner, &mut edges);
    merge_seeded_edges(forward, edges);
}

fn runtime_edges<'a>(
    consumers: impl Iterator<Item = &'a LangFileFacts>,
    resources: &[PathBuf],
    interner: &PathInterner,
    edges: &mut Vec<Edge>,
) {
    let mut readers: FxHashMap<&Path, Vec<&Path>> = FxHashMap::default();
    for file in consumers {
        let paths = file.runtime_files.iter().filter(|target| {
            resources
                .binary_search_by(|path| cmp_os_str_paths(path, target))
                .is_ok()
        });
        push_file_edges(edges, &file.path, paths, EdgeKind::Resource, interner);
        for dir in &file.runtime_dirs {
            readers.entry(dir).or_default().push(&file.path);
        }
    }
    if !readers.is_empty() {
        for path in resources {
            if let Some(files) = path.parent().and_then(|dir| readers.get(dir)) {
                for file in files {
                    push_file_edges(edges, file, [path], EdgeKind::Resource, interner);
                }
            }
        }
    }
}

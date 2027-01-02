//! Resolve native resource facts against the same visible paths as JS resources.
use super::{
    lang_config_from_options, merge_seeded_edges, push_file_edges, AnalysisSession, Edge, EdgeKind,
    EdgeMap, GraphEdgeBuildInputs, LangFileFacts, LangFrontendConfig, PathInterner, SourceStore,
};
use crate::codebase::ts_source::cmp_os_str_paths;
use crate::fx::FxHashMap;
use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[path = "native_file_read_resolve.rs"]
pub(super) mod file_read_resolve;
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
    let resources = inputs.graph_files.resource_candidates();
    // Standalone resource queries (e.g. `dependents --relationship resource`)
    // skip the full native edge builders, so emit native file-read edges here.
    if !inputs.plan.dotnet && !inputs.plan.swift {
        if !options.dotnet_projects.is_empty() {
            let owned = inputs.dotnet_facts.is_none().then(|| {
                crate::codebase::dotnet::collect_dotnet_facts_with_sources(
                    inputs.root,
                    inputs.graph_files.all(),
                    &options.dotnet_projects,
                    Some(sources),
                )
            });
            if let Some(facts) = inputs.dotnet_facts.or(owned.as_ref()) {
                let mut dotnet_edges = Vec::new();
                super::collect_dotnet_file_read_edges(
                    inputs.root, facts, resources, &mut dotnet_edges, &inputs.interner,
                );
                merge_seeded_edges(forward, dotnet_edges);
            }
        }
        if !options.swift_packages.is_empty() || !options.swift_xcode.is_empty() {
            let owned = inputs.swift_facts.is_none().then(|| {
                crate::codebase::swift::collect_swift_facts_with_config(
                    inputs.root,
                    inputs.graph_files.all(),
                    &options.swift_packages,
                    options.swift_toolchain_version.as_deref(),
                    &options.swift_xcode,
                    Some(sources),
                )
            });
            if let Some(facts) = inputs.swift_facts.or(owned.as_ref()) {
                let mut swift_edges = Vec::new();
                super::collect_swift_file_read_edges(
                    inputs.root, facts, resources, &mut swift_edges, &inputs.interner,
                );
                merge_seeded_edges(forward, swift_edges);
            }
        }
    }
    // Cargo projects its own wider fixture edges, including uncertain readers.
    let rust = !inputs.plan.rust_test_plan && !options.rust_packages.is_empty();
    if options.go_modules.is_empty() && options.python_packages.is_empty() && !rust {
        return;
    }
    // Share the full request's facts. A resource-only query has no reason to
    // parse the other configured languages or emit their unrelated edges.
    let config = if inputs.plan.collects_language_frontends() {
        lang_config_from_options(options)
    } else {
        LangFrontendConfig {
            rust_packages: options.rust_packages.clone(),
            go_modules: options.go_modules.clone(),
            go_build: options.go_build.clone(),
            python_packages: options.python_packages.clone(),
            ..Default::default()
        }
    };
    let files = inputs.graph_files.all_shared();
    let facts = session.lang_frontend_facts(inputs.root, &files, &config, sources);
    let mut edges = Vec::new();
    let consumers = facts.go.files.values()
        .chain(facts.python.files.values())
        .chain(facts.rust.files.values().filter(|_| rust));
    runtime_edges(consumers, resources, sources, &inputs.interner, &mut edges);
    go_embed::resolve(&facts.go, resources, sources, &inputs.interner, &mut edges);
    merge_seeded_edges(forward, edges);
}

fn runtime_edges<'a>(
    consumers: impl Iterator<Item = &'a LangFileFacts>,
    resources: &[PathBuf],
    sources: &SourceStore,
    interner: &PathInterner,
    edges: &mut Vec<Edge>,
) {
    let mut readers: FxHashMap<Cow<'_, Path>, Vec<&Path>> = FxHashMap::default();
    // Keep edges to traversed directory links even when the target file
    // is absent. Only visible files receive destination edges.
    let directories = sources
        .plan_links
        .get()
        .filter(|links| !links.directory_links.is_empty());
    let mut links = FxHashMap::default();
    let visible = |target: &Path| {
        resources
            .binary_search_by(|p| cmp_os_str_paths(p, target))
            .ok()
    };
    for file in consumers {
        for link in file.runtime_links.iter().filter(|p| visible(p).is_some()) {
            push_file_edges(edges, &file.path, [link], EdgeKind::Resource, interner);
        }
        for path in &file.runtime_files {
            if visible(path).is_none() {
                if let Some(inputs) = directories {
                    if inputs.links.contains_key(path) {
                        continue;
                    }
                    let (mut targets, followed) =
                        inputs.matched_projection(path, |p| visible(p).is_some());
                    targets.extend(followed);
                    push_file_edges(
                        edges,
                        &file.path,
                        &targets,
                        EdgeKind::Resource,
                        interner,
                    );
                }
                continue;
            }
            push_file_edges(edges, &file.path, [path], EdgeKind::Resource, interner);
            if sources
                .inventory()
                .classification_for_path(path)
                .is_some_and(|kind| kind.is_lexical_symlink())
            {
                let target = links
                    .entry(path)
                    .or_insert_with(|| std::fs::canonicalize(path).ok().and_then(|p| visible(&p)));
                if let Some(index) = *target {
                    push_file_edges(
                        edges,
                        &file.path,
                        [&resources[index]],
                        EdgeKind::Resource,
                        interner,
                    );
                }
            }
        }
        for dir in &file.runtime_dirs {
            let dir = directories
                .and_then(|inputs| {
                    inputs.project_walk(dir, false, |link| {
                        push_file_edges(edges, &file.path, [&link.to_owned()], EdgeKind::Resource, interner);
                    }).pop()
                })
                .map_or(Cow::Borrowed(dir.as_path()), Cow::Owned);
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

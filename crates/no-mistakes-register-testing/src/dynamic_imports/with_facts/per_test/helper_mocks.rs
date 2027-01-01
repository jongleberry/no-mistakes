use super::super::super::runtime::resolve_loads;
use super::loader_uses::LoaderUse;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::dependencies::graph::{DepGraph, GraphFiles};
use no_mistakes_core::codebase::ts_resolver::ScopedImportResolver;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub(in super::super) struct Collected {
    pub(in super::super) mocks: HashSet<PathBuf>,
    pub(in super::super) loader_uses: Vec<LoaderUse>,
}

pub(in super::super) struct Request<'a> {
    pub(in super::super) audit: &'a super::super::receivers::ReceiverAudit,
    pub(in super::super) test_file: &'a Path,
    pub(in super::super) graph: &'a DepGraph,
    pub(in super::super) graph_files: &'a GraphFiles,
    pub(in super::super) visible_files: &'a no_mistakes_core::fx::PathSet,
    pub(in super::super) resolver: &'a ScopedImportResolver<'a>,
    pub(in super::super) shared: &'a CheckFactMap,
    pub(in super::super) excluded: &'a HashSet<PathBuf>,
}

pub(in super::super) fn collect(
    request: Request<'_>,
    collect_loaders: bool,
    projection: super::super::super::runtime::Runtime<'_>,
) -> anyhow::Result<Option<Collected>> {
    let runtime = projection.map_or_else(|| request.graph.test_runtime_overlay(), |r| r.0);
    let mut reached = vec![request.test_file.to_path_buf()];
    let mut loader_uses = Vec::new();
    let mocks = super::super::super::setup_helper_graph::collect(
        (request.graph, Some(runtime)),
        request.test_file,
        request.visible_files,
        request.excluded,
        |file| {
            Ok(request
                .shared
                .ts
                .get(file)
                .and_then(|facts| facts.dynamic_imports.as_ref())
                .map(|dynamic| {
                    resolve_loads(
                        &dynamic.mock_specifiers,
                        file,
                        request.resolver,
                        request.graph_files,
                        runtime,
                    )
                })
                .unwrap_or_default())
        },
        |file| eager_requires(&request, file, runtime),
        |file| {
            request.audit.record(request.shared, file);
            reached.push(file.to_path_buf());
            if !collect_loaders {
                return;
            }
            if let Some(facts) = request
                .shared
                .ts
                .get(file)
                .and_then(|facts| facts.dynamic_imports.as_ref())
            {
                for (specifier, calls) in &facts.bun.loader_calls {
                    loader_uses.extend(calls.iter().map(|call| LoaderUse {
                        source: file.to_path_buf(),
                        specifier: specifier.clone(),
                        name: call.name.clone(),
                        member: call.member.clone(),
                        positions: Vec::new(),
                        initializer: call.initializer,
                        timing_uncertain: call.timing_uncertain,
                    }));
                }
            }
        },
    )?;
    let known = projection.is_none_or(|(edges, gaps)| registrations_known(edges, gaps, &reached));
    Ok(known.then_some(Collected { mocks, loader_uses }))
}

// Only active static loads can register mocks before the test runs. An uncertain
// dynamic import has its own diagnostic and cannot invalidate unrelated checks.
pub(in super::super) fn registrations_known(
    edges: &no_mistakes_core::codebase::dependencies::graph::TestRuntimeEdges,
    gaps: &dashmap::DashSet<PathBuf>,
    reached: &[PathBuf],
) -> bool {
    let mut known = true;
    for path in reached {
        if edges.uncertain_helpers.contains(path) {
            gaps.insert(path.clone());
            known = false;
        }
    }
    known
}

pub(in super::super) fn collect_strict(
    request: Request<'_>,
    runtime: &no_mistakes_core::codebase::dependencies::graph::TestRuntimeEdges,
    reached: &mut Vec<PathBuf>,
) -> anyhow::Result<HashSet<PathBuf>> {
    super::super::super::setup_helper_graph::collect(
        (request.graph, Some(runtime)),
        request.test_file,
        request.visible_files,
        request.excluded,
        |file| {
            let Some(facts) = request.shared.ts.get(file) else {
                anyhow::bail!(
                    "missing shared facts for imported setup helper {}",
                    file.display()
                );
            };
            if let Some(error) = &facts.parse_error {
                anyhow::bail!(no_mistakes_ts_facts::syntax_error::located(
                    file.display(),
                    error
                ));
            }
            let Some(dynamic) = facts.dynamic_imports.as_ref() else {
                anyhow::bail!(
                    "missing dynamic import facts for imported setup helper {}",
                    file.display()
                );
            };
            Ok(resolve_loads(
                &dynamic.mock_specifiers,
                file,
                request.resolver,
                request.graph_files,
                runtime,
            ))
        },
        |file| eager_requires(&request, file, runtime),
        |file| {
            reached.push(file.to_path_buf());
            request.audit.record(request.shared, file);
        },
    )
}

fn eager_requires(
    request: &Request<'_>,
    file: &Path,
    runtime: &no_mistakes_core::codebase::dependencies::graph::TestRuntimeEdges,
) -> HashSet<PathBuf> {
    let specifiers = request
        .shared
        .ts
        .get(file)
        .map(|facts| facts.ts.eager_require_specifiers.clone())
        .unwrap_or_default();
    resolve_loads(
        &specifiers,
        file,
        request.resolver,
        request.graph_files,
        runtime,
    )
}

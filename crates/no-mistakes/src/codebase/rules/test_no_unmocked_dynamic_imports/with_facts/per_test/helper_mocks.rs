use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::dependencies::graph::{DepGraph, GraphFiles};
use crate::codebase::rules::test_no_unmocked_dynamic_imports::runtime::resolve_loads;
use crate::codebase::ts_resolver::ScopedImportResolver;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub(in super::super) struct Request<'a> {
    pub(in super::super) audit: &'a super::super::receivers::ReceiverAudit,
    pub(in super::super) test_file: &'a Path,
    pub(in super::super) graph: &'a DepGraph,
    pub(in super::super) graph_files: &'a GraphFiles,
    pub(in super::super) visible_files: &'a crate::fx::PathSet,
    pub(in super::super) resolver: &'a ScopedImportResolver<'a>,
    pub(in super::super) shared: &'a CheckFactMap,
    pub(in super::super) excluded: &'a HashSet<PathBuf>,
}

pub(in super::super) fn collect(
    request: Request<'_>,
    runtime: Option<&crate::codebase::dependencies::graph::TestRuntimeEdges>,
) -> anyhow::Result<HashSet<PathBuf>> {
    let runtime = runtime.unwrap_or_else(|| request.graph.test_runtime_overlay());
    super::super::super::setup_helper_graph::collect(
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
        |file| request.audit.record(request.shared, file),
    )
}

pub(in super::super) fn collect_strict(
    request: Request<'_>,
    runtime: &crate::codebase::dependencies::graph::TestRuntimeEdges,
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
    runtime: &crate::codebase::dependencies::graph::TestRuntimeEdges,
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

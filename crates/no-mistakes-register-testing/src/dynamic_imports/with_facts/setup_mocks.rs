use super::super::runtime::resolve_loads;
use super::setup_low;
use anyhow::Result;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::dependencies::graph::{DepGraph, GraphFiles};
use no_mistakes_core::config::v2::Unanalyzable;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub(super) struct Request<'a> {
    pub(super) runtime: &'a no_mistakes_core::codebase::dependencies::graph::TestRuntimeEdges,
    pub(super) audit: &'a super::receivers::ReceiverAudit,
    pub(super) root: &'a Path,
    pub(super) setup_files: &'a [PathBuf],
    pub(super) resolver: &'a no_mistakes_core::codebase::ts_resolver::ScopedImportResolver<'a>,
    pub(super) graph: &'a DepGraph,
    pub(super) graph_files: &'a GraphFiles,
    pub(super) visible_files: &'a no_mistakes_core::fx::PathSet,
    pub(super) shared: &'a CheckFactMap,
    pub(super) low: bool,
    pub(super) unanalyzable: Unanalyzable,
}

pub(super) fn with_facts(request: Request<'_>) -> Result<setup_low::Outcome> {
    if request.low {
        return setup_low::from_group(setup_low::Group {
            runtime: request.runtime,
            audit: request.audit,
            files: request.setup_files,
            root: request.root,
            resolver: request.resolver,
            graph: request.graph,
            graph_files: request.graph_files,
            visible_files: request.visible_files,
            shared: request.shared,
            unanalyzable: request.unanalyzable,
        });
    }
    let mut reached = request.setup_files.to_vec();
    Ok(setup_low::Outcome {
        mocks: from_group(request.setup_files, &request, &mut reached)?,
        reached,
        diagnostics: Default::default(),
    })
}

fn from_group(
    files: &[PathBuf],
    request: &Request<'_>,
    reached: &mut Vec<PathBuf>,
) -> Result<HashSet<PathBuf>> {
    let mut mocks = HashSet::new();
    for setup in files {
        request.audit.record(request.shared, setup);
        let Some(file_facts) = request.shared.ts.get(setup) else {
            anyhow::bail!("missing shared facts for {}", setup.display());
        };
        if let Some(error) = &file_facts.parse_error {
            anyhow::bail!(no_mistakes_ts_facts::syntax_error::located(
                setup.display(),
                error
            ));
        }
        let Some(facts) = file_facts.dynamic_imports.as_ref() else {
            anyhow::bail!("missing dynamic import facts for {}", setup.display());
        };
        mocks.extend(resolve_loads(
            &facts.bun.deferred(),
            setup,
            request.resolver,
            request.graph_files,
            request.runtime,
        ));
        mocks.extend(resolve_loads(
            &facts.mock_specifiers,
            setup,
            request.resolver,
            request.graph_files,
            request.runtime,
        ));
        mocks.extend(super::per_test::helper_mocks::collect_strict(
            super::per_test::helper_mocks::Request {
                audit: request.audit,
                test_file: setup,
                graph: request.graph,
                graph_files: request.graph_files,
                visible_files: request.visible_files,
                resolver: request.resolver,
                shared: request.shared,
                excluded: &mocks,
            },
            request.runtime,
            reached,
        )?);
    }
    Ok(mocks)
}

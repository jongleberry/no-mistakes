/// The gaps in the edge kinds of this request that its configuration causes.
fn configuration_diagnostics(
    shared: &SharedTraversalContext,
    plan: graph::GraphBuildPlan,
    roots: &[NodeId],
) -> Vec<crate::codebase::ts_resolver::TsConfigDiagnostic> {
    let mut diagnostics = Vec::new();
    if plan.language_frontends || plan.routes || plan.queues || plan.http {
        let sources = shared.dataset.sources_for(&shared.root);
        let rust = (!shared.config.tests.rust.packages.is_empty()
            && roots
                .iter()
                .filter_map(NodeId::as_file)
                .any(|file| file.extension().is_some_and(|ext| ext == "rs")))
        .then(|| shared.prepared_graph.lang_frontend_config())
        .flatten()
        .map(|config| {
            shared.session.lang_frontend_facts(
                &shared.root,
                &shared.graph_files.all_shared(),
                &config,
                &sources,
            )
        });
        diagnostics.extend(roots.iter().filter_map(NodeId::as_file).filter_map(|file| {
            use crate::codebase::ts_resolver::{TsConfigDiagnostic, TsConfigDiagnosticKind};
            let detail = crate::codebase::lang_frontends::package_scope::gap(
                &shared.root,
                &shared.config,
                file,
                &sources,
                None,
                rust.as_ref()
                    .map_or(&[], |facts| facts.rust.rust_exclusions.as_slice()),
            )?;
            Some(TsConfigDiagnostic {
                kind: TsConfigDiagnosticKind::UnconfiguredLanguage,
                file: Some(file.to_owned()),
                config: None,
                line: None,
                detail,
                candidates: Vec::new(),
            })
        }));
    }
    if plan.needs_dotnet_facts() {
        diagnostics.extend(dotnet_traversal_diagnostics(shared));
    }
    if plan.queues {
        diagnostics.extend(queue_glob_diagnostics(shared));
    }
    diagnostics
}

fn queue_glob_diagnostics(
    shared: &SharedTraversalContext,
) -> impl Iterator<Item = crate::codebase::ts_resolver::TsConfigDiagnostic> {
    use crate::codebase::ts_resolver::{TsConfigDiagnostic, TsConfigDiagnosticKind};
    use crate::queue::globs::{unmatched_globs, UNMATCHED_GLOB_EFFECT};

    unmatched_globs(
        &shared.root,
        &shared.config,
        &shared.dataset.sources_for(&shared.root),
        &shared.dataset.paths_for(&shared.root),
    )
    .into_iter()
    .map(|glob| {
        TsConfigDiagnostic::config(
            TsConfigDiagnosticKind::EmptyQueueGlob,
            &glob.file,
            format!("{}. {UNMATCHED_GLOB_EFFECT}", glob.message),
        )
    })
}

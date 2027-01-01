use super::{FileFactsMap, ImportResolution, PreparedServerAnalysis};
use crate::codebase::dependencies::graph::TsFactLookup;
use crate::codebase::ts_resolver::{VisiblePathLookup, WorkspaceFallbackResolver};

pub(super) fn standalone(facts: &mut FileFactsMap, prepared: &PreparedServerAnalysis) {
    let inputs = &prepared.client_relationships;
    if facts.values().any(|file| !file.loop_paths.is_empty()) {
        expand(
            facts,
            &prepared.facts,
            &inputs.resolver,
            &prepared.session.workspace(&prepared.root),
            inputs.graph_files.as_ref(),
        );
    }
}

pub(super) fn expand(
    facts: &mut FileFactsMap,
    lookup: &dyn TsFactLookup,
    resolver: &dyn ImportResolution,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    visible: &dyn VisiblePathLookup,
) {
    let resolver = WorkspaceFallbackResolver::new(resolver, workspace, visible);
    for (file, data) in facts {
        for (path, site) in std::mem::take(&mut data.loop_paths) {
            let values = data
                .imports
                .iter()
                .find(|i| i.local == path.local)
                .and_then(|import| {
                    let target = resolver.resolve(&import.source, file)?;
                    let module = lookup.get_ts_facts(&target)?;
                    let (_, list) = module
                        .route_lists
                        .iter()
                        .find(|(name, _)| name == &import.imported)?;
                    list.values(&path.column)
                });
            let Some(values) = values else {
                data.diagnostics
                    .push((site.line, "Cannot resolve route iteration paths".into()));
                continue;
            };
            for value in values {
                let mut route = site.clone();
                route.path = format!("{}{}{}", path.prefix, value, path.suffix);
                route.raw_path.clone_from(&route.path);
                data.routes.push(route);
            }
        }
    }
}

// Only a node that traversal expands can contribute an unknown edge.
fn computed_import_diagnostics(
    args: &TraverseArgs,
    shared: &SharedTraversalContext,
    allowed: Option<&std::collections::HashSet<EdgeKind>>,
    direction: Direction,
    roots: &[NodeId],
    entries: &[graph::NodeEntry],
) -> Vec<crate::codebase::ts_resolver::TsConfigDiagnostic> {
    use crate::codebase::dependencies::extract::ImportKind;
    use crate::codebase::ts_resolver::{TsConfigDiagnostic, TsConfigDiagnosticKind};

    let wants = |kind| allowed.is_none_or(|kinds| kinds.contains(&kind));
    if args.depth == Some(0) || !(wants(EdgeKind::DynamicImport) || wants(EdgeKind::Require)) {
        return Vec::new();
    }
    let expanded = roots
        .iter()
        .chain(
            entries
                .iter()
                .filter(|entry| args.depth.is_none_or(|max| entry.depth < max))
                .map(|entry| &entry.node),
        )
        .collect::<Vec<_>>();
    let mut gaps = Vec::new();
    let files = match direction {
        Direction::Deps => expanded
            .iter()
            .filter_map(|node| node.as_file())
            .collect::<Vec<_>>(),
        Direction::Dependents => shared
            .graph_files
            .indexable()
            .iter()
            .map(PathBuf::as_path)
            .collect(),
    };
    for file in files {
        let eager = shared.facts.as_ref().and_then(|map| map.get(file));
        let lazy = eager
            .is_none()
            .then(|| shared.live_lazy_facts.get(file))
            .flatten();
        let Some(facts) = eager.or_else(|| lazy.as_ref().map(|entry| entry.value().as_ref()))
        else {
            continue;
        };
        for import in facts.imports.iter().filter(|import| import.computed) {
            let kind = match import.kind {
                ImportKind::Dynamic => EdgeKind::DynamicImport,
                ImportKind::Require => EdgeKind::Require,
                _ => continue,
            };
            if !wants(kind) {
                continue;
            }
            let glob = facts
                .namespaces
                .computed_globs
                .iter()
                .find(|glob| glob.line == import.line && glob.specifier == import.specifier);
            if matches!(direction, Direction::Dependents)
                && !expanded.iter().any(|node| match node {
                    NodeId::Module(name) => {
                        glob.is_none() && computed_module_match(&import.specifier, name)
                    }
                    _ => node.as_file().is_some_and(|target| {
                        file != target
                            && match glob {
                                Some(glob) => {
                                    crate::codebase::queries::glob_may_load(file, glob, target)
                                }
                                None => crate::codebase::queries::may_load(
                                    file,
                                    &import.specifier,
                                    target,
                                ),
                            }
                    }),
                })
            {
                continue;
            }
            gaps.push(TsConfigDiagnostic {
                kind: TsConfigDiagnosticKind::ComputedImport,
                config: None,
                file: Some(file.to_owned()),
                line: Some(import.line),
                detail: "This traversal is partial because a module path is computed at runtime"
                    .into(),
                candidates: Vec::new(),
            });
            break;
        }
    }
    gaps
}

fn computed_module_match(specifier: &str, module: &str) -> bool {
    specifier
        .split_once("${}")
        .is_none_or(|(prefix, _)| module.starts_with(prefix))
}

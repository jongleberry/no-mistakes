/// The Go and Dart sources that hide a dependency. Dart files are named only when
/// they matter: to a dependency query the files that it reaches, and to a
/// dependents query every file that could depend on the roots.
fn native_source_diagnostics(
    args: &TraverseArgs,
    shared: &SharedTraversalContext,
    allowed: Option<&std::collections::HashSet<EdgeKind>>,
    direction: Direction,
    (roots, entries): (&[NodeId], &[graph::NodeEntry]),
) -> Result<Vec<crate::codebase::ts_resolver::TsConfigDiagnostic>> {
    use crate::codebase::ts_resolver::{TsConfigDiagnostic, TsConfigDiagnosticKind};

    let wanted = |kind| allowed.is_none_or(|kinds| kinds.contains(&kind));
    let go = !shared.config.tests.go.modules.is_empty() && wanted(EdgeKind::GoImplements);
    let dart = !shared.config.tests.dart.packages.is_empty()
        && (wanted(EdgeKind::DartImport) || wanted(EdgeKind::DartReference));
    if !go && !dart {
        return Ok(Vec::new());
    }
    let without_symbols = shared.build_plan.symbols
        && !args.include_symbols
        && !has_callable_relationship(allowed);
    let graph = if without_symbols {
        shared.request_graph_without_symbols_shared(allowed)?
    } else {
        shared.graph_shared()?
    };
    let mut gaps: Vec<(TsConfigDiagnosticKind, &Path, String)> = Vec::new();
    if go {
        let kind = TsConfigDiagnosticKind::UnanalyzableGoSource;
        let errors = graph
            .parse_errors()
            .filter(|(path, _)| path.extension().is_some_and(|ext| ext == "go"));
        gaps.extend(errors.map(|(path, detail)| (kind, path, detail.to_owned())));
        let interfaces = graph.go.interface_gaps.iter();
        gaps.extend(interfaces.map(|(path, detail)| (kind, path.as_path(), detail.clone())));
    }
    if dart {
        let kind = TsConfigDiagnosticKind::UnanalyzableDartSource;
        let entries = entries.iter().map(|entry| &entry.node);
        let reached: std::collections::HashSet<&Path> =
            roots.iter().chain(entries).filter_map(NodeId::as_file).collect();
        let found = graph.dart.gaps().iter().filter(|gap| match direction {
            Direction::Deps => reached.contains(gap.file.as_path()),
            Direction::Dependents => gap.hides_dependency(),
        });
        gaps.extend(found.map(|gap| (kind, gap.file.as_path(), gap.message())));
    }
    gaps.sort_unstable();
    Ok(gaps
        .into_iter()
        .map(|(kind, path, detail)| TsConfigDiagnostic {
            kind,
            config: None,
            file: Some(path.to_path_buf()),
            detail,
            candidates: Vec::new(),
        })
        .collect())
}

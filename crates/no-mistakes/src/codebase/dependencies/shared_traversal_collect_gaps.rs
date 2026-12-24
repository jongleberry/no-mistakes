/// The source that the Go and Rust edges of this report could not be read from.
fn native_gaps(
    args: &TraverseArgs,
    shared: &SharedTraversalContext,
    allowed: Option<&std::collections::HashSet<EdgeKind>>,
    roots: &[NodeId],
) -> Result<Vec<crate::codebase::ts_resolver::TsConfigDiagnostic>> {
    use crate::codebase::ts_resolver::{TsConfigDiagnostic, TsConfigDiagnosticKind as Kind};
    let wanted = |kind| allowed.is_none_or(|kinds| kinds.contains(&kind));
    let tests = &shared.config.tests;
    let go = !tests.go.modules.is_empty() && wanted(EdgeKind::GoImplements);
    let rust = !tests.rust.packages.is_empty()
        && wanted(EdgeKind::RustUse)
        && roots.iter().filter_map(NodeId::as_file).any(is_rust);
    if !go && !rust {
        return Ok(Vec::new());
    }
    let symbols = shared.build_plan.symbols && !args.include_symbols;
    let graph = if symbols && !has_callable_relationship(allowed) {
        shared.request_graph_without_symbols_shared(allowed)?
    } else {
        shared.graph_shared()?
    };
    let mut gaps = Vec::new();
    if go {
        let parse = graph.parse_errors();
        let parse = parse.filter(|(path, _)| path.extension().is_some_and(|ext| ext == "go"));
        gaps.extend(parse.map(|(path, detail)| (Kind::UnanalyzableGoSource, path, detail.into())));
        let interfaces = graph.go.interface_gaps.iter();
        gaps.extend(interfaces.map(|(path, detail)| {
            (Kind::UnanalyzableGoSource, path.as_path(), detail.clone())
        }));
    }
    if rust {
        let includes = graph.rust_test_facts().unread_includes().iter();
        gaps.extend(includes.map(|one| (Kind::UnreadRustInclude, one.file.as_path(), one.message())));
    }
    gaps.sort_unstable();
    let gaps = gaps.into_iter().map(|(kind, path, detail)| TsConfigDiagnostic {
        kind,
        config: None,
        file: Some(path.to_path_buf()),
        detail,
        candidates: Vec::new(),
    });
    Ok(gaps.collect())
}

fn is_rust(file: &Path) -> bool {
    file.extension().is_some_and(|extension| extension == "rs")
}

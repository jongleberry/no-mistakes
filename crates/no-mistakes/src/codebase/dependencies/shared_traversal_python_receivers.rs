/// Instance calls whose receiver class cannot be read statically. They may
/// use the queried method, but a guessed edge would report them as certain.
fn python_receiver_gaps(
    shared: &SharedTraversalContext,
    entrypoints: &[Entrypoint],
) -> Vec<crate::codebase::ts_resolver::TsConfigDiagnostic> {
    use crate::codebase::ts_resolver::{TsConfigDiagnostic, TsConfigDiagnosticKind};
    let mut methods = entrypoints
        .iter()
        .filter(|ep| ep.file.extension().is_some_and(|ext| ext == "py"))
        .filter_map(|ep| Some((ep.file.as_path(), ep.symbol.as_deref()?)))
        .peekable();
    if methods.peek().is_none() {
        return Vec::new();
    }
    let Some(config) = shared.prepared_graph.lang_frontend_config() else {
        return Vec::new();
    };
    let files = shared.graph_files.all_shared();
    let sources = shared.dataset.sources_for(&shared.root);
    let facts = shared
        .session
        .lang_frontend_facts(&shared.root, &files, &config, &sources);
    let mut gaps = Vec::new();
    for (target, name) in methods {
        let Some(method) = crate::codebase::lang_frontends::python_method_target(
            &facts.python,
            target,
            name,
        ) else {
            continue;
        };
        let matches = crate::codebase::lang_frontends::python_method_matches(&facts.python, &method);
        for use_ in matches.uncertain.into_iter().filter(|use_| use_.file != target) {
            gaps.push(TsConfigDiagnostic {
                kind: TsConfigDiagnosticKind::UnprovenPythonReceiver,
                config: None,
                file: Some(use_.file),
                line: Some(use_.line),
                detail: format!(
                    "Dependents may be incomplete. Python receiver types for .{}() calls could not be resolved",
                    method.method
                ),
                candidates: vec![target.to_owned()],
            });
        }
    }
    gaps
}

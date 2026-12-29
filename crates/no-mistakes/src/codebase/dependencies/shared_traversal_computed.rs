// Only a node that traversal expands can contribute an unknown edge.
fn import_source_diagnostics(
    args: &TraverseArgs,
    shared: &SharedTraversalContext,
    allowed: Option<&std::collections::HashSet<EdgeKind>>,
    direction: Direction,
    roots: &[NodeId],
    entries: &[graph::NodeEntry],
) -> Result<Vec<crate::codebase::ts_resolver::TsConfigDiagnostic>> {
    let wants = |kind| allowed.is_none_or(|kinds| kinds.contains(&kind));
    let computed = wants(EdgeKind::DynamicImport)
        || wants(EdgeKind::Require)
        || wants(EdgeKind::WorkspaceImport)
        || wants(EdgeKind::RouteImport);
    let jsdoc = wants(EdgeKind::TypeImport);
    // Use this traversal's fact demand, not the union prepared for a batch.
    // Workspace links, renders and other source edges need no ordinary imports.
    let scripts = !graph::GraphBuildPlan::from_allowed(allowed).ts_fact_plan().is_empty();
    if args.depth == Some(0) || !(computed || jsdoc || scripts) {
        return Ok(Vec::new());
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
    let files: Vec<&Path> = match direction {
        Direction::Deps => expanded.iter().filter_map(|node| node.as_file()).collect(),
        Direction::Dependents => shared
            .graph_files
            .indexable()
            .iter()
            .map(PathBuf::as_path)
            .collect(),
    };
    let mut gaps = Vec::new();
    let mut type_graph = None;
    let lazy_walk = matches!(direction, Direction::Deps) && !args.include_symbols
        && relationships_are_import_only(&args.relationships);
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
        if let Some(detail) = facts.parse_error.as_deref()
            .filter(|_| scripts)
            .and_then(no_mistakes_ts_facts::syntax_error::unlocated)
        {
            use crate::codebase::ts_resolver::{TsConfigDiagnostic, TsConfigDiagnosticKind};
            gaps.push(TsConfigDiagnostic {
                kind: TsConfigDiagnosticKind::SourceParseError,
                file: Some(file.to_owned()),
                detail: format!("{detail}. Dependencies may be missing"),
                config: None,
                line: None,
                candidates: Vec::new(),
            });
        }
        if jsdoc {
            use crate::codebase::ts_resolver::{TsConfigDiagnostic, TsConfigDiagnosticKind};
            if facts.jsdoc_import_count > 0 && !lazy_walk && type_graph.is_none() {
                type_graph = Some(report_graph(args.include_symbols, shared, allowed)?);
            }
            let start = facts.imports.len().saturating_sub(facts.jsdoc_import_count);
            for import in &facts.imports[start..] {
                let target = type_graph.as_ref().and_then(|graph| {
                    graph.import_target_for_kind(file, &import.specifier, import.kind)
                });
                if import.computed || matches!(
                    target,
                    Some(graph::ImportTarget::Unresolved | graph::ImportTarget::Ambiguous)
                ) {
                    gaps.push(TsConfigDiagnostic {
                        kind: TsConfigDiagnosticKind::JsdocImport,
                        config: None,
                        file: Some(file.to_owned()),
                        line: Some(import.line),
                        detail: format!("Incomplete JSDoc type import: {}", import.specifier),
                        candidates: Vec::new(),
                    });
                    break;
                }
            }
        }
        if !computed {
            continue;
        }
        if let Some(gap) = file_computed_diagnostic(file, facts, direction, &expanded, &wants) {
            gaps.push(gap);
        }
    }
    Ok(gaps)
}

fn file_computed_diagnostic(
    file: &Path,
    facts: &crate::codebase::ts_source::facts::TsFileFacts,
    direction: Direction,
    expanded: &[&NodeId],
    wants: &impl Fn(EdgeKind) -> bool,
) -> Option<crate::codebase::ts_resolver::TsConfigDiagnostic> {
    use crate::codebase::dependencies::extract::ImportKind;

    for import in facts.imports.iter().filter(|import| import.computed) {
        let glob = facts
            .namespaces
            .computed_globs
            .iter()
            .find(|glob| glob.line == import.line && glob.specifier == import.specifier);
        if !computed_import_selected(import.kind, glob.is_some(), &import.specifier, wants) {
            continue;
        }
        let allows_modules = if import.kind == ImportKind::Dynamic {
            wants(EdgeKind::DynamicImport)
        } else {
            wants(EdgeKind::Require)
        };
        if matches!(direction, Direction::Dependents)
            && !computed_import_may_match(file, import, glob, expanded, allows_modules)
        {
            continue;
        }
        return Some(computed_import_diagnostic(file, Some(import.line)));
    }
    if facts.namespaces.computed_created_require
        && wants(EdgeKind::Require)
        && (matches!(direction, Direction::Deps) || created_require_may_match(file, expanded))
    {
        return Some(computed_import_diagnostic(file, None));
    }
    None
}

fn computed_import_selected(
    kind: crate::codebase::dependencies::extract::ImportKind,
    is_glob: bool,
    specifier: &str,
    wants: &impl Fn(EdgeKind) -> bool,
) -> bool {
    use crate::codebase::dependencies::extract::ImportKind;

    match kind {
        ImportKind::Dynamic => {
            wants(EdgeKind::DynamicImport)
                || (!is_glob
                    && (wants(EdgeKind::RouteImport)
                        || (wants(EdgeKind::WorkspaceImport) && !specifier.starts_with('.'))))
        }
        ImportKind::Require => {
            wants(EdgeKind::Require)
                || (wants(EdgeKind::WorkspaceImport) && !specifier.starts_with('.'))
        }
        _ => false,
    }
}

fn computed_import_may_match(
    file: &Path,
    import: &crate::codebase::dependencies::extract::ExtractedImport,
    glob: Option<&crate::codebase::dependencies::extract::ComputedGlob>,
    expanded: &[&NodeId],
    allows_modules: bool,
) -> bool {
    expanded.iter().any(|node| match node {
        NodeId::Module(name) => {
            allows_modules && glob.is_none() && computed_module_match(&import.specifier, name)
        }
        _ => node.as_file().is_some_and(|target| {
            file != target
                && match glob {
                    Some(glob) => crate::codebase::queries::glob_may_load(file, glob, target),
                    None => crate::codebase::queries::may_load(file, &import.specifier, target),
                }
        }),
    })
}

fn created_require_may_match(file: &Path, expanded: &[&NodeId]) -> bool {
    expanded.iter().any(|node| match node {
        NodeId::Module(_) => true,
        _ => node.as_file().is_some_and(|target| file != target),
    })
}

fn computed_import_diagnostic(
    file: &Path,
    line: Option<u32>,
) -> crate::codebase::ts_resolver::TsConfigDiagnostic {
    use crate::codebase::ts_resolver::{TsConfigDiagnostic, TsConfigDiagnosticKind};

    TsConfigDiagnostic {
        kind: TsConfigDiagnosticKind::ComputedImport,
        config: None,
        file: Some(file.to_owned()),
        line,
        detail: "This traversal is partial because a module path is computed at runtime".into(),
        candidates: Vec::new(),
    }
}

fn computed_module_match(specifier: &str, module: &str) -> bool {
    specifier
        .split_once("${}")
        .is_none_or(|(prefix, _)| module.starts_with(prefix))
}

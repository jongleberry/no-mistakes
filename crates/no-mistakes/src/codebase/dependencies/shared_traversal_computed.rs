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
    let wants_type_import = wants(EdgeKind::TypeImport);
    let jsdoc = wants_type_import || wants(EdgeKind::WorkspaceTypeImport);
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
            .chain(shared.graph_files.all().iter().filter(|p| {
                crate::codebase::ts_source::facts::collect::components::is_component(p)
            }))
            .map(PathBuf::as_path)
            .collect(),
    };
    let mut gaps = Vec::new();
    let mut type_graph = None;
    let lazy_walk = matches!(direction, Direction::Deps) && !args.include_symbols
        && relationships_are_import_only(&args.relationships);
    if wants(EdgeKind::AssetImport) && shared.dataset.sources_for(&shared.root).has_sass_loads() {
        gaps.extend(sass_gaps(report_graph(args.include_symbols, shared, allowed)?.as_ref(), direction, &expanded));
    }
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
        if let Some(detail) = file_source_gap(file, facts, scripts, shared) {
            gaps.push(source_parse_error_diagnostic(file, &detail));
        }
        if jsdoc && !lazy_walk {
            if !facts.jsdoc.imports.is_empty() && type_graph.is_none() {
                type_graph = Some(report_graph(args.include_symbols, shared, allowed)?);
            }
            if let Some(gap) = file_jsdoc_gap(file, facts, direction, &expanded, type_graph.as_deref(), wants_type_import) {
                let kind = crate::codebase::ts_resolver::TsConfigDiagnosticKind::JsdocImport;
                gaps.push(source_gap_diagnostic(kind, file, Some(gap.0), gap.1));
            }
        }
        if !computed {
            continue;
        }
        if let Some(gap) = file_computed_line(file, facts, direction, &expanded, &wants) {
            gaps.push(source_gap_diagnostic(
                crate::codebase::ts_resolver::TsConfigDiagnosticKind::ComputedImport,
                file,
                gap,
                "This traversal is partial because a module path is computed at runtime".into(),
            ));
        }
    }
    Ok(gaps)
}

fn file_jsdoc_gap(
    file: &Path, facts: &crate::codebase::ts_source::facts::TsFileFacts,
    direction: Direction, expanded: &[&NodeId],
    type_graph: Option<&graph::DepGraph>, wants_type_import: bool,
) -> Option<(u32, String)> {
    let may_hit = |spec: Option<&str>| {
        !matches!(direction, Direction::Dependents)
            || expanded.iter().any(|n| n.as_file().is_some_and(|t| crate::codebase::queries::jsdoc_gap_may_name_target(file, spec, t)))
    };
    if let Some(gap) = facts.jsdoc.gaps.first().filter(|_| may_hit(None)) {
        return Some((gap.line, format!("Incomplete JSDoc type import: {}", gap.text)));
    }
    facts.jsdoc.imports.iter().filter(|i| wants_type_import || !i.specifier.starts_with('.')).find_map(|import| {
        let target = type_graph.and_then(|g| g.import_target_for_kind(file, &import.specifier, import.kind));
        matches!(target, Some(graph::ImportTarget::Unresolved | graph::ImportTarget::Ambiguous))
            .then_some(()).filter(|_| may_hit(Some(&import.specifier)))
            .map(|_| (import.line, format!("Incomplete JSDoc type import: {}", import.specifier)))
    })
}

fn file_computed_line(
    file: &Path,
    facts: &crate::codebase::ts_source::facts::TsFileFacts,
    direction: Direction,
    expanded: &[&NodeId],
    wants: &impl Fn(EdgeKind) -> bool,
) -> Option<Option<u32>> {
    use crate::codebase::dependencies::extract::ImportKind;
    for import in facts.imports.iter().filter(|import| import.computed) {
        let glob = facts.namespaces.computed_globs.iter().find(|g| g.line == import.line && g.specifier == import.specifier);
        if !computed_import_selected(import.kind, glob.is_some(), &import.specifier, wants) {
            continue;
        }
        let allows_modules = wants(if import.kind == ImportKind::Dynamic { EdgeKind::DynamicImport } else { EdgeKind::Require });
        if matches!(direction, Direction::Dependents) && !computed_import_may_match(file, import, glob, expanded, allows_modules) {
            continue;
        }
        return Some(Some(import.line));
    }
    if facts.namespaces.computed_created_require && wants(EdgeKind::Require)
        && (matches!(direction, Direction::Deps)
            || expanded.iter().any(|n| matches!(n, NodeId::Module(_)) || n.as_file().is_some_and(|t| file != t)))
    {
        return Some(None);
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

fn source_gap_diagnostic(
    kind: crate::codebase::ts_resolver::TsConfigDiagnosticKind,
    file: &Path,
    line: Option<u32>,
    detail: String,
) -> crate::codebase::ts_resolver::TsConfigDiagnostic {
    crate::codebase::ts_resolver::TsConfigDiagnostic {
        kind,
        config: None,
        file: Some(file.to_owned()),
        line,
        detail,
        candidates: Vec::new(),
    }
}

fn computed_module_match(specifier: &str, module: &str) -> bool {
    specifier
        .split_once("${}")
        .is_none_or(|(prefix, _)| module.starts_with(prefix))
}

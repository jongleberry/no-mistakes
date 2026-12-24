/// What resolves the imports of the rendered components.
#[derive(Clone, Copy)]
struct ReactImports<'a> {
    resolver: &'a dyn crate::codebase::ts_resolver::ImportResolution,
    workspace: Option<&'a crate::codebase::workspace_resolution::IndexedWorkspaceMap>,
    graph_files: &'a GraphFiles,
}

fn collect_react_render_edges(
    root: &Path,
    facts: Option<&dyn TsFactLookup>,
    files: &[PathBuf],
    interner: &PathInterner,
    imports: ReactImports<'_>,
) -> Vec<Edge> {
    let Some(facts) = facts else {
        return Vec::new();
    };
    let graph_files: HashSet<PathBuf> = files.iter().cloned().collect();
    let no_workspace = Default::default();
    let workspace = imports.workspace.unwrap_or(&no_workspace);

    files
        .par_iter()
        .filter_map(|path| {
            facts
                .get_ts_facts(path)
                .map(|file_facts| (path, file_facts))
        })
        .flat_map_iter(|(path, file_facts)| {
            file_facts
                .react_components
                .iter()
                .flat_map(|component| {
                    let written = component.children.iter().map(|child| {
                        Some(crate::codebase::ts_resolver::normalize_path(
                            &no_mistakes_invocation::RepoPath::resolve_os_path(root, &child.file),
                        ))
                    });
                    let imported = component.rendered.iter().map(|child| {
                        crate::codebase::import_lookup::source_import(
                            imports.resolver,
                            workspace,
                            imports.graph_files,
                            child.specifier.as_deref()?,
                            path,
                        )
                    });
                    written.chain(imported).flatten().filter_map(|child_path| {
                        if child_path == *path {
                            return None;
                        }
                        if !graph_files.contains(&child_path) {
                            return None;
                        }
                        Some((
                            NodeId::file_in(interner, path),
                            NodeId::file_in(interner, child_path),
                            EdgeKind::ReactRender,
                        ))
                    })
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

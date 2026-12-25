struct FileGlobOutputs {
    path: PathBuf,
    edges: Vec<Edge>,
    unresolved: Vec<(String, u32)>,
    glob_targets: Vec<GlobImportTarget>,
    unresolved_globs: Vec<no_mistakes_ts_facts::extract::ComputedGlob>,
}

fn collect_file_glob_outputs(
    inputs: &GraphEdgeBuildInputs<'_>,
    glob_inputs: &GlobMatchInputs<'_>,
    path: &Path,
    facts: &TsFileFacts,
) -> FileGlobOutputs {
    let mut edges = Vec::new();
    let mut unresolved = Vec::new();
    let mut seen_unresolved = crate::fx::fx_set();
    let mut glob_targets = Vec::new();
    let mut unresolved_globs = Vec::new();
    for glob in &facts.namespaces.import_meta_globs {
        for (input, line) in unresolved_alias_inputs(glob_inputs, path, glob) {
            if seen_unresolved.insert((line, input.clone())) {
                unresolved.push((input, line));
            }
        }
        let import_name = glob.import_name.as_deref().filter(|name| *name != "*");
        let unread = glob_inputs.unresolved_patterns(path, glob);
        if !glob.asset_query && unread.iter().any(|raw| may_match_code(raw)) {
            unresolved_globs.push(no_mistakes_ts_facts::extract::ComputedGlob {
                line: glob.line,
                specifier: String::new(),
                patterns: unread,
                rooted: false,
                import_name: import_name.map(str::to_owned),
            });
        }
        let Some(rules) = glob_rules(glob_inputs, path, &glob.patterns, glob.base.as_deref())
        else {
            continue;
        };
        let kind = if glob.eager {
            EdgeKind::Import
        } else {
            EdgeKind::ConditionalDynamicImport
        };
        for target in inputs.graph_files.iter_visible() {
            if target != path && glob_includes(&rules, target, glob.exhaustive) {
                edges.push((
                    NodeId::file_in(&inputs.interner, path),
                    NodeId::file_in(&inputs.interner, target),
                    kind,
                ));
                glob_targets.push(GlobImportTarget {
                    target: target.to_path_buf(),
                    import_name: import_name.map(str::to_owned),
                    asset_query: glob.asset_query,
                });
            }
        }
    }
    FileGlobOutputs {
        path: path.to_path_buf(),
        edges,
        unresolved,
        glob_targets,
        unresolved_globs,
    }
}

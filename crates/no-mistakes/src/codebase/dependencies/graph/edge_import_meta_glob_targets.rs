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
        if !glob.asset_query {
            if let Some(unread_glob) = unresolved_code_glob(glob_inputs, path, glob) {
                unresolved_globs.push(unread_glob);
            }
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
        for target in glob_candidates(inputs.graph_files, &rules) {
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

/// A positive rule can match only below its base. Normalized graph paths
/// are byte-sorted, so a shared base bounds the scan. Keep component and
/// exclusion checks in glob_includes, including for same-prefix siblings.
fn glob_candidates<'a>(
    files: &'a GraphFiles,
    rules: &[GlobRule],
) -> impl Iterator<Item = &'a PathBuf> {
    let mut bases = rules
        .iter()
        .filter(|rule| !rule.negative)
        .map(|rule| rule.base.as_path());
    let range = match bases.next() {
        None => 0..0,
        Some(base)
            if !no_mistakes_invocation::platform::path::is_windows_host()
                && bases.all(|other| other == base) =>
        {
            let candidates = paths_with_prefix(files.all(), base);
            let start = files
                .all
                .partition_point(|path| path.as_os_str() < base.as_os_str());
            start..start + candidates.len()
        }
        // Windows paths can use either separator for the same component.
        Some(_) => 0..files.all.len(),
    };
    files.all[range.clone()]
        .iter()
        .zip(&files.visible[range])
        .filter_map(|(path, flag)| (*flag == 1).then_some(path))
}

#[cfg(test)]
#[path = "edge_import_meta_glob_targets_tests.rs"]
mod edge_import_meta_glob_targets_tests;

fn emit_package_edges(
    facts: &LangFactMap,
    kind: EdgeKind,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    for (pkg, files) in &facts.files_by_package {
        let Some(root) = facts
            .package_roots
            .get(pkg)
            .map(PathBuf::as_path)
            .or_else(|| package_root_file(files))
        else {
            continue;
        };
        push_file_edges(edges, root, files, kind, interner);
    }
}

fn emit_path_dep_package_edges(
    facts: &LangFactMap,
    kind: EdgeKind,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    for (from_pkg, to_pkg) in &facts.package_path_deps {
        let Some(from_files) = facts.files_by_package.get(from_pkg) else {
            continue;
        };
        let Some(from_root) = facts
            .package_roots
            .get(from_pkg)
            .map(PathBuf::as_path)
            .or_else(|| package_root_file(from_files))
        else {
            continue;
        };
        let Some(to_files) = facts.files_by_package.get(to_pkg) else {
            continue;
        };
        push_file_edges(edges, from_root, to_files, kind, interner);
    }
}

fn package_root_file(files: &std::collections::BTreeSet<PathBuf>) -> Option<&Path> {
    let named = |want: &str| {
        files
            .iter()
            .find(|path| path.file_name().and_then(|name| name.to_str()) == Some(want))
    };
    named("lib.rs")
        .or_else(|| named("main.rs"))
        .or_else(|| named("composer.json"))
        .or_else(|| named("mod.rs"))
        .or_else(|| files.iter().next())
        .map(PathBuf::as_path)
}

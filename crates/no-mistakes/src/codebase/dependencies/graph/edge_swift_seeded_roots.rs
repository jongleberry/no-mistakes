fn build_swift_allowed_roots_map<'a>(
    facts: &'a crate::codebase::swift::SwiftFactMap,
    visible: &FxHashMap<(&Path, &str), SwiftVisibleTargets<'_>>,
    members: &mut FxHashMap<&'a Path, SwiftFileMemberships<'a>>,
    mut owner: impl FnMut(&Path) -> Option<&'a crate::codebase::swift::SwiftPackageFacts>,
) -> (Vec<Vec<PathBuf>>, FxHashMap<&'a Path, usize>) {
    let mut root_sets: Vec<Vec<PathBuf>> = Vec::new();
    let mut interned: FxHashMap<Vec<PathBuf>, usize> = fx_map();
    let mut file_allowed_roots: FxHashMap<&'a Path, usize> = fx_map();
    for file in facts.files.values() {
        let package = owner(&file.path);
        let membership = members.entry(&file.path).or_default();
        membership.primary = file.target.as_deref();
        let owners = &mut membership.targets;
        // Some fact producers supply only a primary target and no member list.
        if let (Some(pkg), Some(name)) = (package, &file.target) {
            if let Some(target) = pkg.targets.get(name).filter(|t| t.members.is_empty()) {
                owners.push((pkg, target));
            }
        }
        let roots = swift_allowed_roots(owners, package, visible);
        let idx = *interned.entry(roots.clone()).or_insert_with(|| {
            root_sets.push(roots.clone());
            root_sets.len() - 1
        });
        file_allowed_roots.insert(file.path.as_path(), idx);
    }
    (root_sets, file_allowed_roots)
}

type SwiftNamedFileMaps<'a> = (
    FxHashMap<&'a str, Vec<&'a Path>>,
    FxHashMap<&'a Path, Vec<&'a str>>,
);

fn build_swift_import_maps<'a>(
    facts: &'a crate::codebase::swift::SwiftFactMap,
) -> SwiftNamedFileMaps<'a> {
    let mut importers: FxHashMap<&'a str, Vec<&'a Path>> = fx_map();
    for file in facts.files.values() {
        for import in &file.imports {
            importers
                .entry(import.as_str())
                .or_default()
                .push(file.path.as_path());
        }
    }
    let mut targets_by_file: FxHashMap<&'a Path, Vec<&'a str>> = fx_map();
    for (target, files) in &facts.files_by_target {
        for path in files {
            targets_by_file
                .entry(path.as_path())
                .or_default()
                .push(target.as_str());
        }
    }
    (importers, targets_by_file)
}

fn build_swift_reference_maps<'a>(
    facts: &'a crate::codebase::swift::SwiftFactMap,
) -> SwiftNamedFileMaps<'a> {
    let mut referrers: FxHashMap<&'a str, Vec<&'a Path>> = fx_map();
    for file in facts.files.values() {
        for reference in &file.references {
            referrers
                .entry(reference.as_str())
                .or_default()
                .push(file.path.as_path());
        }
    }
    let mut decls_by_file: FxHashMap<&'a Path, Vec<&'a str>> = fx_map();
    for (decl, files) in &facts.declarations {
        for path in files {
            decls_by_file
                .entry(path.as_path())
                .or_default()
                .push(decl.as_str());
        }
    }
    (referrers, decls_by_file)
}

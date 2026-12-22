fn build_swift_allowed_roots_map<'a>(
    facts: &'a crate::codebase::swift::SwiftFactMap,
    owning_packages: &FxHashMap<&'a Path, Vec<usize>>,
    member_targets: &FxHashMap<&'a Path, Vec<(usize, &'a str)>>,
) -> (Vec<Vec<PathBuf>>, FxHashMap<&'a Path, usize>) {
    let mut root_sets: Vec<Vec<PathBuf>> = Vec::new();
    let mut target_root_idx: FxHashMap<(usize, &'a str), usize> = fx_map();
    let mut pkg_fallback_idx: Vec<usize> = Vec::with_capacity(facts.packages.len());
    for (pkg_idx, package) in facts.packages.iter().enumerate() {
        let mut fallback = vec![package.package_root.clone()];
        fallback.extend(package.targets.values().flat_map(|t| t.roots.iter().cloned()));
        fallback.sort();
        fallback.dedup();
        pkg_fallback_idx.push(root_sets.len());
        root_sets.push(fallback);
        for target in package.targets.values() {
            let idx = root_sets.len();
            root_sets.push(swift_dependency_roots(facts, package, target));
            target_root_idx.insert((pkg_idx, target.name.as_str()), idx);
        }
    }
    let mut file_allowed_roots: FxHashMap<&'a Path, usize> = fx_map();
    for file in facts.files.values() {
        let Some(owners) = owning_packages.get(file.path.as_path()) else {
            continue;
        };
        let members = member_targets.get(file.path.as_path()).map(Vec::as_slice).unwrap_or(&[]);
        let matched = matched_root_indices_for_file(
            facts,
            file,
            owners,
            members,
            &target_root_idx,
            &pkg_fallback_idx,
        );
        if matched.len() == 1 {
            file_allowed_roots.insert(file.path.as_path(), matched[0]);
        } else if !matched.is_empty() {
            let mut merged: Vec<PathBuf> = matched
                .iter()
                .flat_map(|&idx| root_sets[idx].iter().cloned())
                .collect();
            merged.sort();
            merged.dedup();
            let idx = root_sets.len();
            root_sets.push(merged);
            file_allowed_roots.insert(file.path.as_path(), idx);
        }
    }
    (root_sets, file_allowed_roots)
}

fn matched_root_indices_for_file<'a>(
    facts: &'a crate::codebase::swift::SwiftFactMap,
    file: &crate::codebase::swift::SwiftFileFacts,
    owners: &[usize],
    members: &[(usize, &'a str)],
    target_root_idx: &FxHashMap<(usize, &'a str), usize>,
    pkg_fallback_idx: &[usize],
) -> Vec<usize> {
    let mut matched = Vec::new();
    for &pkg_idx in owners {
        let mut hit = false;
        for &(m_pkg, m_target) in members {
            if m_pkg == pkg_idx {
                if let Some(&idx) = target_root_idx.get(&(pkg_idx, m_target)) {
                    matched.push(idx);
                    hit = true;
                }
            }
        }
        let pkg = &facts.packages[pkg_idx];
        let empty_member_match = file
            .target
            .as_deref()
            .and_then(|name| pkg.targets.get(name))
            .filter(|target| target.members.is_empty())
            .and_then(|target| target_root_idx.get(&(pkg_idx, target.name.as_str())).copied());
        if let Some(idx) = empty_member_match {
            if !matched.contains(&idx) {
                matched.push(idx);
            }
            hit = true;
        }
        if !hit {
            matched.push(pkg_fallback_idx[pkg_idx]);
        }
    }
    matched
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

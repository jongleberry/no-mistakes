fn collect_swift_import_edges(
    facts: &crate::codebase::swift::SwiftFactMap,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    collect_swift_imports_with_observer(facts, edges, interner, || {});
}

fn collect_swift_imports_with_observer(
    facts: &crate::codebase::swift::SwiftFactMap,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
    mut on_target_build: impl FnMut(),
) {
    // Import visibility depends on the complete allowed root set, including
    // local packages. Files with the same roots can share the filtered nodes.
    let (roots, by_file) = build_swift_allowed_roots_map(facts);
    let mut visible: FxHashMap<(usize, &str), Vec<(&Path, NodeId)>> = fx_map();
    for file in facts.files.values() {
        let scope = by_file[file.path.as_path()];
        for import in &file.imports {
            let Some(files) = facts.files_by_target.get(import) else {
                continue;
            };
            let targets = visible.entry((scope, import)).or_insert_with(|| {
                on_target_build();
                files.iter()
                    .filter(|path| roots[scope].iter().any(|root| path.starts_with(root)))
                    .map(|path| (path.as_path(), NodeId::file_in(interner, path)))
                    .collect()
            });
            push_swift_file_edges(edges, &file.path, targets, EdgeKind::SwiftImport, interner);
        }
    }
}

fn collect_swift_reference_edges(
    facts: &crate::codebase::swift::SwiftFactMap,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    collect_swift_references_with_owner(facts, edges, interner, |path| {
        swift_owning_package(facts, path)
    });
}

fn collect_swift_references_with_owner<'a>(
    facts: &'a crate::codebase::swift::SwiftFactMap,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
    mut owner: impl FnMut(&Path) -> Option<&'a crate::codebase::swift::SwiftPackageFacts>,
) {
    collect_swift_helper_edges(facts, edges, interner);
    // Resolve ownership once per file, including Xcode membership, instead
    // of scanning the packages for both endpoints of every reference.
    let owners: FxHashMap<_, _> = facts.files.values().map(|file| {
        (file.path.as_path(), (file.target.as_deref(), owner(&file.path)))
    }).collect();
    for file in facts.files.values() {
        let allowed_roots = swift_allowed_roots(facts, file);
        let source_pkg = owners[file.path.as_path()].1;
        for reference in &file.references {
            if let Some(target_files) = facts.declarations.get(reference) {
                // Declaration paths are already unique and ordered.
                for target in target_files {
                    if target != &file.path
                        && allowed_roots.iter().any(|root| target.starts_with(root))
                        && owners.get(target.as_path()).is_none_or(|&(name, package)| {
                            swift_packages_visible(file, source_pkg, name, package)
                        })
                    {
                        edges.push((
                            NodeId::file_in(interner, &file.path),
                            NodeId::file_in(interner, target),
                            EdgeKind::SwiftReference,
                        ));
                    }
                }
            }
        }
    }
}

fn swift_target_visible(
    facts: &crate::codebase::swift::SwiftFactMap,
    source: &crate::codebase::swift::SwiftFileFacts,
    target: &Path,
) -> bool {
    swift_packages_visible(
        source,
        swift_owning_package(facts, &source.path),
        facts.files.get(target).and_then(|file| file.target.as_deref()),
        swift_owning_package(facts, target),
    )
}

fn swift_packages_visible(
    source: &crate::codebase::swift::SwiftFileFacts,
    source_pkg: Option<&crate::codebase::swift::SwiftPackageFacts>,
    name: Option<&str>,
    package: Option<&crate::codebase::swift::SwiftPackageFacts>,
) -> bool {
    let (Some(target_name), Some(target_pkg)) = (name, package) else {
        return true;
    };
    let source_target = source_pkg.and_then(|pkg| pkg.targets.get(source.target.as_ref()?));
    // External products may use a different name from their target. Keep
    // package-root filtering for those and for unsupported source layouts.
    if source_target.is_none()
        || source_pkg.is_some_and(|pkg| pkg.identity_path() != target_pkg.identity_path())
    {
        return !target_pkg
            .targets
            .get(target_name)
            .is_some_and(|meta| meta.is_test);
    }
    source.target.as_deref() == Some(target_name)
        || source_target.is_some_and(|meta| meta.dependencies.iter().any(|dep| dep == target_name))
}

fn swift_allowed_roots(
    facts: &crate::codebase::swift::SwiftFactMap,
    file: &crate::codebase::swift::SwiftFileFacts,
) -> Vec<PathBuf> {
    let owners = swift_owning_packages(facts, &file.path);
    if owners.is_empty() {
        return Vec::new();
    }
    let mut roots = Vec::new();
    for package in owners {
        let mut matched_target = false;
        for target in package.targets.values() {
            if target.members.iter().any(|member| member == &file.path)
                || (target.members.is_empty() && file.target.as_deref() == Some(&target.name))
            {
                matched_target = true;
                roots.extend(swift_dependency_roots(facts, package, target));
            }
        }
        if !matched_target {
            // A Swift file can be in a custom or unsupported target layout. Keep
            // imports within its package causal instead of dropping every edge.
            roots.push(package.package_root.clone());
            roots.extend(package.targets.values().flat_map(|t| t.roots.iter().cloned()));
        }
    }
    roots.sort();
    roots.dedup();
    roots
}

/// Bare calls in a test module may refer to its own helpers. Declared
/// dependencies already have package edges. A sibling is not in scope. The full
/// builder pushes each (caller, helper) pair forward and the seeded reverse
/// builder inverts it.
fn for_each_swift_helper_edge<'a>(
    facts: &'a crate::codebase::swift::SwiftFactMap,
    mut visit: impl FnMut(&'a Path, &'a Path),
) {
    for target in facts
        .packages
        .iter()
        .flat_map(|pkg| pkg.targets.values())
        .filter(|t| t.is_test)
    {
        let members: std::collections::HashSet<_> = target.members.iter().collect();
        for file in target
            .members
            .iter()
            .filter_map(|path| facts.files.get(path))
        {
            for call in &file.helper_calls {
                for helper in facts.declarations.get(call).into_iter().flatten() {
                    if helper != &file.path && members.contains(helper) {
                        visit(&file.path, helper);
                    }
                }
            }
        }
    }
}

fn collect_swift_helper_edges(
    facts: &crate::codebase::swift::SwiftFactMap,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    for_each_swift_helper_edge(facts, |from, to| {
        edges.push((
            NodeId::file_in(interner, from),
            NodeId::file_in(interner, to),
            EdgeKind::SwiftReference,
        ));
    });
}

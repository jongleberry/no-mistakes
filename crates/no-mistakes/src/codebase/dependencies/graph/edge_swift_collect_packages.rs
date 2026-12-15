fn collect_swift_package_edges(
    facts: &crate::codebase::swift::SwiftFactMap,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    for package in &facts.packages {
        for target in package.targets.values() {
            let source_files: Vec<_> = if target.members.is_empty() {
                facts
                    .files
                    .values()
                    .filter(|file| file.target.as_ref() == Some(&target.name))
                    .collect()
            } else {
                target
                    .members
                    .iter()
                    .filter_map(|path| facts.files.get(path))
                    .collect()
            };
            let source_files: Vec<_> = source_files
                .into_iter()
                .filter(|file| {
                    swift_owning_package(facts, &file.path)
                        .is_some_and(|owner| owner.package_root == package.package_root)
                })
                .collect();
            if source_files.is_empty() {
                continue;
            }
            for dependency in &target.dependencies {
                let dependency_targets =
                    swift_dependency_targets(facts, package, target, dependency);
                let dep_files: Vec<_> = facts
                    .files
                    .values()
                    .filter(|file| {
                        dependency_targets.iter().any(|(root, names)| {
                            swift_owning_package(facts, &file.path)
                                .is_some_and(|owner| owner.package_root == *root)
                                && file
                                    .target
                                    .as_ref()
                                    .is_some_and(|name| names.contains(name))
                        })
                    })
                    .collect();
                for source in &source_files {
                    for dependency in &dep_files {
                        if source.path != dependency.path {
                            edges.push((
                                NodeId::file_in(interner, &source.path),
                                NodeId::file_in(interner, &dependency.path),
                                EdgeKind::SwiftPackageDependency,
                            ));
                        }
                    }
                }
            }
        }
    }
}

fn swift_dependency_roots(
    facts: &crate::codebase::swift::SwiftFactMap,
    source_package: &crate::codebase::swift::SwiftPackageFacts,
    target: &crate::codebase::swift::SwiftTargetFacts,
) -> Vec<PathBuf> {
    let mut roots = vec![source_package.package_root.clone()];
    for dependency in &target.dependencies {
        roots.extend(
            swift_dependency_packages(facts, source_package, target, dependency)
                .into_iter()
                .map(|package| package.package_root.clone()),
        );
    }
    roots.sort();
    roots.dedup();
    roots
}

pub(crate) fn swift_dependency_targets(
    facts: &crate::codebase::swift::SwiftFactMap,
    source_package: &crate::codebase::swift::SwiftPackageFacts,
    target: &crate::codebase::swift::SwiftTargetFacts,
    dependency: &str,
) -> Vec<(PathBuf, Vec<String>)> {
    swift_dependency_packages(facts, source_package, target, dependency)
        .into_iter()
        .filter_map(|package| {
            if package.package_root == source_package.package_root {
                return Some((package.package_root.clone(), vec![dependency.to_owned()]));
            }
            let names = package.products.get(dependency).cloned().or_else(|| {
                package
                    .targets
                    .contains_key(dependency)
                    .then(|| vec![dependency.to_string()])
            })?;
            Some((package.package_root.clone(), names))
        })
        .collect()
}

fn swift_dependency_packages<'a>(
    facts: &'a crate::codebase::swift::SwiftFactMap,
    source_package: &'a crate::codebase::swift::SwiftPackageFacts,
    target: &crate::codebase::swift::SwiftTargetFacts,
    dependency: &str,
) -> Vec<&'a crate::codebase::swift::SwiftPackageFacts> {
    let explicit_identity = target.product_packages.get(dependency);
    if explicit_identity.is_none() && source_package.targets.contains_key(dependency) {
        return vec![source_package];
    }
    // A local target and an explicitly qualified product can both be
    // declared with the same name. Keep the local module only if requested.
    let local = target.local_dependencies.contains(dependency)
        && source_package.targets.contains_key(dependency);
    source_package
        .local_package_bindings
        .iter()
        .filter(|(_, identity)| explicit_identity.is_none_or(|expected| expected == *identity))
        .filter_map(|(local, _)| {
            let root = crate::codebase::ts_resolver::normalize_path(
                &source_package.package_root.join(local),
            );
            facts
                .packages
                .iter()
                .find(|package| package.package_root == root)
        })
        .filter(|package| {
            explicit_identity.is_some()
                || package.products.contains_key(dependency)
                || package.targets.contains_key(dependency)
        })
        .chain(local.then_some(source_package))
        .collect()
}

fn swift_owning_package<'a>(
    facts: &'a crate::codebase::swift::SwiftFactMap,
    path: &Path,
) -> Option<&'a crate::codebase::swift::SwiftPackageFacts> {
    facts
        .packages
        .iter()
        .filter(|package| path.starts_with(&package.package_root))
        .max_by_key(|package| package.package_root.components().count())
}

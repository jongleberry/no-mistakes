// Computed source lists can give one file multiple owners. Use the same
// package-scoped membership for both endpoints instead of a primary name.
fn swift_target_members<'a>(
    facts: &'a crate::codebase::swift::SwiftFactMap,
    package: &'a crate::codebase::swift::SwiftPackageFacts,
    target: &'a crate::codebase::swift::SwiftTargetFacts,
) -> std::collections::BTreeSet<&'a PathBuf> {
    let owned = |path: &&PathBuf| {
        swiftpm_owning_package(facts, path)
            .is_some_and(|owner| owner.identity_path() == package.identity_path())
    };
    if package.xcode.is_some() {
        return target
            .members
            .iter()
            .filter(|path| facts.files.contains_key(*path))
            .collect();
    }
    if target.members.is_empty() {
        return facts
            .files
            .values()
            .filter(|file| file.target.as_ref() == Some(&target.name))
            .map(|file| &file.path)
            .filter(owned)
            .collect();
    }
    target
        .members
        .iter()
        .filter(|path| facts.files.contains_key(*path))
        .filter(owned)
        .collect()
}

fn collect_swift_package_edges(
    facts: &crate::codebase::swift::SwiftFactMap,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    for package in &facts.packages {
        for target in package.targets.values() {
            let source_files = swift_target_members(facts, package, target);
            if source_files.is_empty() {
                continue;
            }
            let mut dependencies = std::collections::BTreeSet::new();
            for (owner, member) in swift_target_dependencies(facts, package, target) {
                dependencies.extend(swift_target_members(facts, owner, member));
            }
            let nodes: Vec<_> = dependencies.into_iter()
                .map(|path| (path.as_path(), NodeId::file_in(interner, path)))
                .collect();
            for source in source_files {
                push_swift_file_edges(edges, source, &nodes, EdgeKind::SwiftPackageDependency, interner);
            }
        }
    }
}

fn swift_dependency_roots(
    facts: &crate::codebase::swift::SwiftFactMap,
    source_package: &crate::codebase::swift::SwiftPackageFacts,
    target: &crate::codebase::swift::SwiftTargetFacts,
) -> Vec<PathBuf> {
    let mut packages = vec![source_package];
    for dependency in &target.dependencies {
        let found = swift_dependency_packages(facts, source_package, target, dependency);
        packages.extend(found);
    }
    packages.extend(swift_local_packages(facts, source_package, |identity| {
        target.import_packages.contains(identity)
    }));
    let mut roots = Vec::new();
    for package in packages {
        roots.push(package.package_root.clone());
        let targets = package.targets.values();
        roots.extend(targets.flat_map(|t| t.roots.iter().cloned()));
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
    let source_key = source_package.identity_path();
    swift_dependency_packages(facts, source_package, target, dependency)
        .into_iter()
        .filter_map(|package| {
            let package_key = package.identity_path();
            if package_key == source_key {
                return Some((package_key.to_path_buf(), vec![dependency.to_owned()]));
            }
            let names = package.products.get(dependency).cloned().or_else(|| {
                package
                    .targets
                    .contains_key(dependency)
                    .then(|| vec![dependency.to_string()])
            })?;
            Some((package_key.to_path_buf(), names))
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
    swift_local_packages(facts, source_package, |identity| {
        explicit_identity.is_none_or(|expected| expected == identity)
    })
    .filter(|package| {
        explicit_identity.is_some()
            || package.products.contains_key(dependency)
            || package.targets.contains_key(dependency)
    })
    .chain(local.then_some(source_package))
    .collect()
}

/// The packages that `source_package` references by path, by their identity.
fn swift_local_packages<'a>(
    facts: &'a crate::codebase::swift::SwiftFactMap,
    source_package: &'a crate::codebase::swift::SwiftPackageFacts,
    is_wanted: impl Fn(&str) -> bool,
) -> impl Iterator<Item = &'a crate::codebase::swift::SwiftPackageFacts> {
    let bindings = source_package.local_package_bindings.iter();
    bindings.filter_map(move |(local, identity)| {
        if !is_wanted(identity) {
            return None;
        }
        let root = source_package.package_root.join(local);
        let key = crate::codebase::ts_resolver::normalize_path(&root);
        facts
            .packages
            .iter()
            .find(|package| package.identity_path() == key)
    })
}

fn swiftpm_owning_package<'a>(
    facts: &'a crate::codebase::swift::SwiftFactMap,
    path: &Path,
) -> Option<&'a crate::codebase::swift::SwiftPackageFacts> {
    facts
        .packages
        .iter()
        .filter(|package| package.xcode.is_none() && path.starts_with(&package.package_root))
        .max_by_key(|package| package.package_root.components().count())
}

fn swift_owning_packages<'a>(
    facts: &'a crate::codebase::swift::SwiftFactMap,
    path: &Path,
) -> Vec<&'a crate::codebase::swift::SwiftPackageFacts> {
    let mut owners: Vec<_> = facts
        .packages
        .iter()
        .filter(|package| {
            package.xcode.is_some()
                && package
                    .targets
                    .values()
                    .any(|target| target.members.iter().any(|member| member == path))
        })
        .collect();
    if let Some(swiftpm) = swiftpm_owning_package(facts, path) {
        owners.push(swiftpm);
    }
    owners
}

#[cfg(test)]
thread_local! {
    static SWIFT_OWNER_LOOKUPS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}
fn swift_owning_package<'a>(
    facts: &'a crate::codebase::swift::SwiftFactMap,
    path: &Path,
) -> Option<&'a crate::codebase::swift::SwiftPackageFacts> {
    #[cfg(test)]
    SWIFT_OWNER_LOOKUPS.with(|count| count.set(count.get() + 1));
    swift_owning_packages(facts, path).into_iter().next()
}

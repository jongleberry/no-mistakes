struct SwiftVisibleTargets<'a> {
    targets: FxHashSet<(&'a Path, &'a str)>,
    open_packages: FxHashSet<&'a Path>,
}

/// Computes the transitive closure of targets visible to `source_target` inside
/// `source_pkg`. External packages are narrowed to targets reachable through
/// declared product/target dependencies unless their manifest declarations are
/// incomplete, in which case the package is added to `open_packages` so all of
/// its non-test targets remain conservatively visible.
fn swift_visible_targets<'a>(
    facts: &'a crate::codebase::swift::SwiftFactMap,
    source_pkg: &'a crate::codebase::swift::SwiftPackageFacts,
    source_target: &'a crate::codebase::swift::SwiftTargetFacts,
) -> SwiftVisibleTargets<'a> {
    let mut visible = SwiftVisibleTargets {
        targets: fx_set(),
        open_packages: fx_set(),
    };
    let mut queue = VecDeque::new();
    let start_key = (source_pkg.identity_path(), source_target.name.as_str());
    visible.targets.insert(start_key);
    queue.push_back((source_pkg, source_target));
    while let Some((pkg, target)) = queue.pop_front() {
        for dep_pkg in swift_local_packages(facts, pkg, |identity| {
            target.import_packages.contains(identity)
        }) {
            visible.open_packages.insert(dep_pkg.identity_path());
        }
        for dep in &target.dependencies {
            let dep_pkgs = swift_dependency_packages(facts, pkg, target, dep);
            let resolved = swift_dependency_targets(facts, pkg, target, dep);
            for dep_pkg in dep_pkgs {
                let dep_key = dep_pkg.identity_path();
                let mut matched_any = false;
                for (resolved_key, names) in &resolved {
                    if resolved_key.as_path() != dep_key {
                        continue;
                    }
                    if !names.is_empty() {
                        matched_any = true;
                    }
                    for name in names {
                        if let Some(member) = dep_pkg.targets.get(name.as_str()) {
                            let member_key = (dep_key, member.name.as_str());
                            if visible.targets.insert(member_key) {
                                queue.push_back((dep_pkg, member));
                            }
                        } else if dep_key != pkg.identity_path() {
                            visible.open_packages.insert(dep_key);
                        }
                    }
                }
                let incomplete = dep_pkg.targets.is_empty()
                    || dep_pkg.has_unread_products
                    || !dep_pkg.manifest_gaps.is_empty()
                    || dep_pkg.partial_products.contains(dep)
                    || dep_pkg.targets.values().any(|t| t.guessed_root)
                    || !matched_any;
                if dep_key != pkg.identity_path() && incomplete {
                    visible.open_packages.insert(dep_key);
                }
            }
        }
    }
    visible
}

fn swift_dependency_roots(
    facts: &crate::codebase::swift::SwiftFactMap,
    source_package: &crate::codebase::swift::SwiftPackageFacts,
    target: &crate::codebase::swift::SwiftTargetFacts,
) -> Vec<PathBuf> {
    let visible = swift_visible_targets(facts, source_package, target);
    let source_key = source_package.identity_path();
    let mut roots = vec![source_package.package_root.clone()];
    roots.extend(
        source_package
            .targets
            .values()
            .flat_map(|t| t.roots.iter().cloned()),
    );
    for package in &facts.packages {
        let pkg_key = package.identity_path();
        if pkg_key == source_key {
            continue;
        }
        if visible.open_packages.contains(pkg_key) {
            roots.push(package.package_root.clone());
            roots.extend(package.targets.values().flat_map(|t| t.roots.iter().cloned()));
            continue;
        }
        for member in package.targets.values() {
            if visible.targets.contains(&(pkg_key, member.name.as_str())) {
                if member.roots.is_empty() {
                    roots.push(package.package_root.clone());
                } else {
                    roots.extend(member.roots.iter().cloned());
                }
            }
        }
    }
    roots.sort();
    roots.dedup();
    roots
}

fn swift_build_visible_targets_map(
    facts: &crate::codebase::swift::SwiftFactMap,
) -> FxHashMap<(&Path, &str), SwiftVisibleTargets<'_>> {
    let mut map = fx_map();
    for package in &facts.packages {
        let pkg_key = package.identity_path();
        for target in package.targets.values() {
            let visible = swift_visible_targets(facts, package, target);
            map.insert((pkg_key, target.name.as_str()), visible);
        }
    }
    map
}

fn swift_packages_visible_with_map<'a>(
    facts: &'a crate::codebase::swift::SwiftFactMap,
    source: &crate::codebase::swift::SwiftFileFacts,
    source_pkg: Option<&'a crate::codebase::swift::SwiftPackageFacts>,
    name: Option<&str>,
    package: Option<&'a crate::codebase::swift::SwiftPackageFacts>,
    visible_map: Option<&FxHashMap<(&'a Path, &'a str), SwiftVisibleTargets<'a>>>,
) -> bool {
    let (Some(target_name), Some(target_pkg)) = (name, package) else {
        return true;
    };
    let Some(src_pkg) = source_pkg else {
        return !target_pkg
            .targets
            .get(target_name)
            .is_some_and(|meta| meta.is_test);
    };
    let Some(src_target) = source
        .target
        .as_ref()
        .and_then(|target| src_pkg.targets.get(target))
    else {
        return !target_pkg
            .targets
            .get(target_name)
            .is_some_and(|meta| meta.is_test);
    };
    let target_key = target_pkg.identity_path();
    if src_pkg.identity_path() == target_key {
        return source.target.as_deref() == Some(target_name)
            || src_target.dependencies.iter().any(|dep| dep == target_name);
    }
    if target_pkg
        .targets
        .get(target_name)
        .is_some_and(|meta| meta.is_test)
    {
        return false;
    }
    let key = (src_pkg.identity_path(), src_target.name.as_str());
    if let Some(visible) = visible_map.and_then(|map| map.get(&key)) {
        return visible.open_packages.contains(target_key)
            || visible.targets.contains(&(target_key, target_name));
    }
    let visible = swift_visible_targets(facts, src_pkg, src_target);
    visible.open_packages.contains(target_key)
        || visible.targets.contains(&(target_key, target_name))
}

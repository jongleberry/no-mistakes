struct SwiftVisibleTargets<'a> {
    targets: FxHashSet<(&'a Path, &'a str)>,
    open_packages: FxHashSet<&'a Path>,
    roots: Vec<PathBuf>,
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
        roots: Vec::new(),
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
    visible.roots = swift_dependency_roots(facts, source_pkg, &visible);
    visible
}

fn swift_dependency_roots(
    facts: &crate::codebase::swift::SwiftFactMap,
    source_package: &crate::codebase::swift::SwiftPackageFacts,
    visible: &SwiftVisibleTargets<'_>,
) -> Vec<PathBuf> {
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
            roots.extend(
                package
                    .targets
                    .values()
                    .flat_map(|t| t.roots.iter().cloned()),
            );
            continue;
        }
        for member in package.targets.values() {
            if visible.targets.contains(&(pkg_key, member.name.as_str())) {
                if member.roots.is_empty() {
                    roots.push(package.package_root.clone());
                } else {
                    roots.extend(member.roots.iter().cloned());
                    // Xcode roots cover synchronized folders only. An explicit
                    // Sources entry can live outside all of those folders.
                    if package.xcode.is_some() {
                        roots.extend(
                            member
                                .members
                                .iter()
                                .filter(|path| {
                                    !member.roots.iter().any(|root| path.starts_with(root))
                                })
                                .cloned(),
                        );
                    }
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
    use rayon::prelude::*;

    let targets: Vec<_> = facts
        .packages
        .iter()
        .flat_map(|package| {
            package
                .targets
                .values()
                .map(move |target| (package, target))
        })
        .collect();
    targets
        .par_iter()
        .map(|&(package, target)| {
            let key = (package.identity_path(), target.name.as_str());
            (key, swift_visible_targets(facts, package, target))
        })
        .collect()
}

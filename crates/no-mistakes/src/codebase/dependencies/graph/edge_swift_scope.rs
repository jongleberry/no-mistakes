type SwiftMembership<'a> = (
    &'a crate::codebase::swift::SwiftPackageFacts,
    &'a crate::codebase::swift::SwiftTargetFacts,
);

struct SwiftScope<'a> {
    members: FxHashMap<&'a Path, Vec<SwiftMembership<'a>>>,
    visible: FxHashMap<(&'a Path, &'a str), SwiftVisibleTargets<'a>>,
    roots: Vec<Vec<PathBuf>>,
    by_file: FxHashMap<&'a Path, usize>,
}

impl<'a> SwiftScope<'a> {
    fn new(facts: &'a crate::codebase::swift::SwiftFactMap) -> Self {
        Self::with_owner(facts, |path| swiftpm_owning_package(facts, path))
    }

    fn with_owner(
        facts: &'a crate::codebase::swift::SwiftFactMap,
        owner: impl FnMut(&Path) -> Option<&'a crate::codebase::swift::SwiftPackageFacts>,
    ) -> Self {
        // Explicit memberships include every Xcode project and shared SwiftPM target.
        let mut members: FxHashMap<&Path, Vec<SwiftMembership<'a>>> = fx_map();
        for package in &facts.packages {
            for target in package.targets.values() {
                for path in &target.members {
                    members.entry(path).or_default().push((package, target));
                }
            }
        }
        let visible = swift_build_visible_targets_map(facts);
        let (roots, by_file) = build_swift_allowed_roots_map(facts, &visible, &mut members, owner);
        Self {
            members,
            visible,
            roots,
            by_file,
        }
    }

    fn allows(&self, from: &Path, to: &Path) -> bool {
        self.by_file
            .get(from)
            .is_some_and(|&idx| self.roots[idx].iter().any(|root| to.starts_with(root)))
    }

    fn target_visible(&self, from: &Path, to: &Path) -> bool {
        let Some(targets) = self.members.get(to).filter(|list| !list.is_empty()) else {
            return true;
        };
        let Some(sources) = self.members.get(from).filter(|list| !list.is_empty()) else {
            return targets.iter().any(|(_, target)| !target.is_test);
        };
        sources.iter().any(|&(pkg, source)| {
            let key = pkg.identity_path();
            let visible = &self.visible[&(key, source.name.as_str())];
            targets.iter().any(|&(package, target)| {
                let dest = package.identity_path();
                if key == dest {
                    return source.name == target.name
                        || source.dependencies.contains(&target.name);
                }
                !target.is_test
                    && (visible.open_packages.contains(dest)
                        || visible.targets.contains(&(dest, target.name.as_str())))
            })
        })
    }
}

fn swift_allowed_roots(
    owners: &[SwiftMembership<'_>],
    package: Option<&crate::codebase::swift::SwiftPackageFacts>,
    visible: &FxHashMap<(&Path, &str), SwiftVisibleTargets<'_>>,
) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    for &(pkg, target) in owners {
        let scope = &visible[&(pkg.identity_path(), target.name.as_str())];
        roots.extend(scope.roots.iter().cloned());
    }
    // Unsupported SwiftPM layouts still keep package-local imports.
    if let Some(pkg) = package.filter(|pkg| {
        !owners
            .iter()
            .any(|(p, _)| p.identity_path() == pkg.identity_path())
    }) {
        roots.push(pkg.package_root.clone());
        roots.extend(pkg.targets.values().flat_map(|t| t.roots.iter().cloned()));
    }
    roots.sort();
    roots.dedup();
    roots
}

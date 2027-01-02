/// Package manifests and resolved pins affect every target in their own
/// package. Both graph builders consume this one iteration so the per-package
/// decisions — which files belong to the package, how Package.resolved pairs,
/// and how local package manifests connect — cannot drift between them. The
/// full builder pushes each pair as a forward edge; the seeded reverse
/// builder inverts them. Both callback paths borrow for `'a`, so consumers may
/// retain them.
fn for_each_swift_manifest_edge<'a>(
    facts: &'a crate::codebase::swift::SwiftFactMap,
    all_files: &'a [PathBuf],
    mut visit: impl FnMut(&'a Path, &'a Path),
) {
    // Every manifest endpoint is in `all_files` — `visible_package_manifests`
    // retains nothing else — so interning through it loses nothing and ties
    // both endpoints to one lifetime for the reverse builder.
    let interned: FxHashMap<&'a Path, &'a Path> = all_files
        .iter()
        .map(|path| (path.as_path(), path.as_path()))
        .collect();
    for package in &facts.packages {
        let manifests = crate::codebase::swift::visible_package_manifests(package, all_files);
        if manifests.is_empty() {
            continue;
        }
        let pkg_files: Vec<&PathBuf> = if package.xcode.is_some() {
            package
                .targets
                .values()
                .flat_map(|target| target.members.iter())
                .filter(|path| facts.files.contains_key(*path))
                .collect()
        } else {
            facts
                .files
                .values()
                .filter(|f| {
                    swiftpm_owning_package(facts, &f.path)
                        .is_some_and(|o| o.package_root == package.package_root)
                })
                .map(|f| &f.path)
                .collect()
        };
        let resolved = interned.get(package.package_root.join("Package.resolved").as_path()).copied();
        for manifest in &manifests {
            let Some(&manifest) = interned.get(manifest.as_path()) else {
                continue;
            };
            for file in &pkg_files {
                if file.as_path() != manifest {
                    visit(file, manifest);
                }
            }
            if let Some(resolved) = resolved {
                visit(manifest, resolved);
            }
        }
        for local in &package.local_package_paths {
            let local_root = crate::codebase::ts_resolver::normalize_path(&package.package_root.join(local));
            for dep in all_files.iter().filter(|p| p.parent() == Some(local_root.as_path()) && crate::codebase::swift::is_swift_manifest_file(p)) {
                for file in &pkg_files {
                    visit(file, dep);
                }
            }
        }
    }
}

/// Package manifests and resolved pins affect every target in their own package.
/// Keep these as ordinary canonical graph edges: test planning can then start at a
/// changed dependency file and use the same reverse traversal as source changes.
fn collect_swift_manifest_edges(
    facts: &crate::codebase::swift::SwiftFactMap,
    all_files: &[PathBuf],
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    for_each_swift_manifest_edge(facts, all_files, |from, to| {
        edges.push((NodeId::file_in(interner, from), NodeId::file_in(interner, to), EdgeKind::SwiftPackageDependency));
    });
}

/// A route file references the handler it registers. Both graph builders
/// consume this one iteration so the eligibility, handler short-name and
/// package-scope rules cannot drift: the full builder pushes each pair as a
/// forward edge, the seeded reverse builder inverts them.
fn for_each_swift_route_ref<'a>(
    root: &Path,
    facts: &'a crate::codebase::swift::SwiftFactMap,
    options: &GraphConfigOptions,
    mut visit: impl FnMut(&'a Path, &'a Path),
) {
    let Some(globset) = options.project_route_globset.as_ref() else {
        return;
    };
    for file in facts.files.values() {
        let rel = file.path.strip_prefix(root).unwrap_or(&file.path);
        if !globset.is_match(no_mistakes_invocation::RepoPath::slash_os_display(rel)) {
            continue;
        }
        let owner_pkg = swift_owning_package(facts, &file.path).map(|pkg| &pkg.package_root);
        for route in &file.routes {
            let short = route.handler.rsplit('.').next().unwrap_or(&route.handler);
            if let Some(targets) = facts.declarations.get(short) {
                // `targets` is already a BTreeSet, so filtering in place keeps
                // the full builder's deterministic order without a copy.
                for target in targets.iter().filter(|target| {
                    owner_pkg.is_none()
                        || swift_owning_package(facts, target).map(|pkg| &pkg.package_root)
                            == owner_pkg
                }) {
                    if target.as_path() != file.path.as_path() {
                        visit(&file.path, target);
                    }
                }
            }
        }
    }
}

fn collect_swift_route_edges(
    root: &Path,
    facts: &crate::codebase::swift::SwiftFactMap,
    options: &GraphConfigOptions,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    for_each_swift_route_ref(root, facts, options, |route_file, target| {
        edges.push((
            NodeId::file_in(interner, route_file),
            NodeId::file_in(interner, target),
            EdgeKind::RouteRef,
        ));
    });
}


fn push_swift_file_edges(
    edges: &mut Vec<Edge>,
    source: &Path,
    target_files: &[(&Path, NodeId)],
    kind: EdgeKind,
    interner: &PathInterner,
) {
    if target_files.is_empty() {
        return;
    }
    let from = NodeId::file_in(interner, source);
    for (path, node) in target_files {
        if *path != source {
            edges.push((from.clone(), node.clone(), kind));
        }
    }
}

/// The targets a target's declared dependencies resolve to, each with its
/// package. The full builder links their members forward and the seeded reverse
/// builder inverts the same pairs.
fn swift_target_dependencies<'a>(
    facts: &'a crate::codebase::swift::SwiftFactMap,
    package: &'a crate::codebase::swift::SwiftPackageFacts,
    target: &'a crate::codebase::swift::SwiftTargetFacts,
) -> impl Iterator<
    Item = (
        &'a crate::codebase::swift::SwiftPackageFacts,
        &'a crate::codebase::swift::SwiftTargetFacts,
    ),
> {
    target
        .dependencies
        .iter()
        .flat_map(move |dependency| {
            swift_dependency_targets(facts, package, target, dependency)
        })
        .filter_map(move |(key, names)| {
            let owner = facts.packages.iter().find(|p| p.identity_path() == key)?;
            Some((owner, names))
        })
        .flat_map(|(owner, names)| {
            names
                .into_iter()
                .filter_map(move |name| owner.targets.get(&name).map(|member| (owner, member)))
        })
}

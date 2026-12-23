/// Package manifests and resolved pins affect every target in their own
/// package. Both graph builders consume this one iteration so the per-package
/// decisions — which files belong to the package, how Package.resolved pairs,
/// and how local package manifests connect — cannot drift between them. The
/// full builder pushes each pair as a forward edge; the seeded reverse
/// builder inverts them. Paths in the callback borrow from local scratch, so
/// consumers needing retention must look them up in `all_files`.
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

fn collect_swift_http_edges(
    route_def_inputs: SwiftRouteDefInputs<'_>,
    facts: &crate::codebase::swift::SwiftFactMap,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    let typed_routes = swift_typed_route_defs(&route_def_inputs);
    if typed_routes.is_empty() {
        return;
    }
    for file in facts.files.values() {
        if !file.http_call_facts.is_empty() {
            for call in &file.http_call_facts {
                for (def_file, def_method, def_pattern, implicit_head) in &typed_routes {
                    if def_file != &file.path
                        && crate::codebase::lang_frontends::methods_compatible(
                            &call.method,
                            def_method,
                            *implicit_head,
                        )
                        && crate::codebase::ts_routes::matcher::matches(&call.path, def_pattern)
                    {
                        edges.push((
                            NodeId::file_in(interner, file.path.as_path()),
                            NodeId::file_in(interner, def_file),
                            EdgeKind::HttpCall,
                        ));
                    }
                }
            }
        } else {
            for path in &file.endpoint_paths {
                for (def_file, _, def_pattern, _) in &typed_routes {
                    if def_file != &file.path
                        && crate::codebase::ts_routes::matcher::matches(path, def_pattern)
                    {
                        edges.push((
                            NodeId::file_in(interner, file.path.as_path()),
                            NodeId::file_in(interner, def_file),
                            EdgeKind::HttpCall,
                        ));
                    }
                }
            }
        }
    }
}

fn swift_typed_route_defs(inputs: &SwiftRouteDefInputs<'_>) -> Vec<(PathBuf, String, String, bool)> {
    let root = inputs.root;
    let config_options = inputs.config_options;
    let mut route_defs = Vec::new();
    if let (Some(backend_pattern), Some(register_object)) = (
        resolved_backend_pattern(config_options),
        resolved_backend_register_object(config_options),
    ) {
        if let Some(gs) = compile_graph_glob(&backend_pattern) {
            for (file, pattern) in collect_backend_routes_from_graph_inputs(
                root,
                inputs.all_files,
                &register_object,
                &gs,
                inputs.ts_facts,
                config_options.test_filter.as_ref(),
            ) {
                route_defs.push((file, "*".to_string(), pattern, false));
            }
        }
    }
    if let Some(route_globset) = config_options.project_route_globset.as_ref() {
        for route in collect_project_server_routes(ProjectRouteDefInputs {
            root,
            all_files: inputs.all_files,
            tsconfig: inputs.tsconfig,
            tsconfig_catalog: inputs.tsconfig_catalog,
            route_globset,
            facts: inputs.ts_facts,
            test_filter: config_options.test_filter.as_ref(),
            session: inputs.session,
        }) {
            let file = no_mistakes_invocation::RepoPath::resolve_os_path(root, &route.file);
            let implicit_head = route.serves_head_for_get();
            for pattern in route.client_matching_patterns() {
                route_defs.push((file.clone(), route.method.clone(), pattern, implicit_head));
            }
        }
    }
    for (file, pattern) in collect_next_route_handler_defs(root, inputs.all_files, config_options) {
        route_defs.push((file, "*".to_string(), pattern, false));
    }
    route_defs.sort();
    route_defs.dedup();
    route_defs
}

fn push_swift_file_edges(
    edges: &mut Vec<Edge>,
    source: &Path,
    target_files: &std::collections::BTreeSet<PathBuf>,
    kind: EdgeKind,
    interner: &PathInterner,
) {
    for target in target_files.iter().filter(|target| target.as_path() != source) {
        edges.push((NodeId::file_in(interner, source), NodeId::file_in(interner, target), kind));
    }
}

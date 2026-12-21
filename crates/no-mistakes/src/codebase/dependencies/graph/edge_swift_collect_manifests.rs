/// Package manifests and resolved pins affect every target in their own package.
/// Keep these as ordinary canonical graph edges: test planning can then start at a
/// changed dependency file and use the same reverse traversal as source changes.
fn collect_swift_manifest_edges(
    facts: &crate::codebase::swift::SwiftFactMap,
    all_files: &[PathBuf],
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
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
                    swift_owning_package(facts, &f.path)
                        .is_some_and(|o| o.package_root == package.package_root)
                })
                .map(|f| &f.path)
                .collect()
        };
        let resolved = package.package_root.join("Package.resolved");
        let has_resolved = all_files.contains(&resolved);
        for manifest in &manifests {
            for file in &pkg_files {
                if *file != manifest {
                    edges.push((NodeId::file_in(interner, file), NodeId::file_in(interner, manifest), EdgeKind::SwiftPackageDependency));
                }
            }
            if has_resolved {
                edges.push((NodeId::file_in(interner, manifest), NodeId::file_in(interner, &resolved), EdgeKind::SwiftPackageDependency));
            }
        }
        for local in &package.local_package_paths {
            let local_root = crate::codebase::ts_resolver::normalize_path(&package.package_root.join(local));
            for dep in all_files.iter().filter(|p| p.parent() == Some(local_root.as_path()) && crate::codebase::swift::is_swift_manifest_file(p)) {
                for file in &pkg_files {
                    edges.push((NodeId::file_in(interner, file), NodeId::file_in(interner, dep), EdgeKind::SwiftPackageDependency));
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
                let scoped: std::collections::BTreeSet<_> = targets
                    .iter()
                    .filter(|target| {
                        owner_pkg.is_none()
                            || swift_owning_package(facts, target).map(|pkg| &pkg.package_root)
                                == owner_pkg
                    })
                    .cloned()
                    .collect();
                push_swift_file_edges(edges, &file.path, &scoped, EdgeKind::RouteRef, interner);
            }
        }
    }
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
    for target in target_files {
        if target != source {
            edges.push((
                NodeId::file_in(interner, source),
                NodeId::file_in(interner, target),
                kind,
            ));
        }
    }
}

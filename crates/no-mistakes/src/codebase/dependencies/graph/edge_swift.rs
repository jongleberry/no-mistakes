struct SwiftRouteDefInputs<'a> {
    route_projection: Arc<RouteProjection>,
    root: &'a Path,
    tsconfig: &'a TsConfig,
    tsconfig_catalog: Option<&'a crate::codebase::ts_resolver::TsConfigCatalog>,
    all_files: &'a [PathBuf],
    config_options: &'a GraphConfigOptions,
    ts_facts: Option<&'a dyn TsFactLookup>,
    session: &'a crate::codebase::analysis_session::AnalysisSession,
}

pub struct SwiftReverseSeeds {
    #[doc(hidden)]
    pub inputs: Vec<PathBuf>,
    #[doc(hidden)]
    pub expansion: Vec<PathBuf>,
}

struct SwiftEdgeInputs<'a> {
    resource_candidates: &'a [PathBuf],
    include_resources: bool,
    route_projection: Arc<RouteProjection>,
    root: &'a Path,
    tsconfig: &'a TsConfig,
    tsconfig_catalog: Option<&'a crate::codebase::ts_resolver::TsConfigCatalog>,
    all_files: &'a [PathBuf],
    config_options: Option<&'a GraphConfigOptions>,
    ts_facts: Option<&'a dyn TsFactLookup>,
    prepared_facts: Option<&'a crate::codebase::swift::SwiftFactMap>,
    sources: Option<&'a crate::codebase::ts_source::SourceStore>,
    session: &'a crate::codebase::analysis_session::AnalysisSession,
    reverse_seeds: Option<&'a SwiftReverseSeeds>,
}

fn collect_swift_edges_with_facts(
    inputs: SwiftEdgeInputs<'_>,
    interner: &PathInterner,
) -> Vec<Edge> {
    let Some(config_options) = inputs.config_options else {
        return Vec::new();
    };
    if config_options.swift_packages.is_empty() && config_options.swift_xcode.is_empty() {
        return Vec::new();
    }
    let owned_facts = inputs.prepared_facts.is_none().then(|| {
        crate::codebase::swift::collect_swift_facts_with_config(
            inputs.root,
            inputs.all_files,
            &config_options.swift_packages,
            config_options.swift_toolchain_version.as_deref(),
            &config_options.swift_xcode,
            inputs.sources,
        )
    });
    let facts = inputs
        .prepared_facts
        .or(owned_facts.as_ref())
        .expect("Swift facts are prepared or collected");
    if facts.files.is_empty() {
        return Vec::new();
    }

    let mut edges = Vec::new();
    if let Some(seeds) = inputs.reverse_seeds {
        let resources = inputs.include_resources.then_some(inputs.resource_candidates);
        edges.extend(collect_swift_seeded_edges(inputs.root, facts, inputs.all_files, config_options, seeds, resources, interner));
    } else {
        let scope = SwiftScope::new(facts);
        collect_scoped_swift_imports(facts, &mut edges, interner, &scope, || {});
        collect_scoped_swift_references(facts, &mut edges, interner, &scope);
        collect_swift_package_edges(facts, &mut edges, interner);
        collect_swift_manifest_edges(facts, inputs.all_files, &mut edges, interner);
        collect_swift_route_edges(inputs.root, facts, config_options, &mut edges, interner);
        if inputs.include_resources {
            collect_swift_file_read_edges(inputs.root, facts, inputs.resource_candidates, &mut edges, interner);
        }
    }
    collect_swift_resources(facts, inputs.resource_candidates, &mut edges, interner);
    collect_swift_http_edges(
        SwiftRouteDefInputs {
            route_projection: inputs.route_projection.clone(),
            root: inputs.root,
            tsconfig: inputs.tsconfig,
            tsconfig_catalog: inputs.tsconfig_catalog,
            all_files: inputs.all_files,
            config_options,
            ts_facts: inputs.ts_facts,
            session: inputs.session,
        },
        facts,
        &mut edges,
        interner,
    );
    edges
}

include!("edge_swift_file_reads.rs");
include!("edge_swift_seeded_index.rs");
include!("edge_swift_seeded_roots.rs");
include!("edge_swift_seeded_maps.rs");
include!("edge_swift_seeded_helpers.rs");
include!("edge_swift_seeded.rs");

struct ResourceOwner<'a> {
    members: Vec<&'a PathBuf>,
    root: Option<&'a Path>,
    excluded: &'a [PathBuf],
}

/// SwiftPM and Xcode bundle these inputs for the target as a whole. A file
/// need not mention the resource by name to depend on the resulting bundle.
fn collect_swift_resources(
    facts: &crate::codebase::swift::SwiftFactMap,
    candidates: &[PathBuf],
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    let mut owners = crate::fx::FxHashMap::<PathBuf, Vec<ResourceOwner<'_>>>::default();
    for package in &facts.packages {
        for target in package.targets.values().filter(|t| !t.resources.is_empty()) {
            let members = swift_target_members(facts, package, target);
            for resource in &target.resources {
                for_each_resource_path(target, resource, |path, root| {
                    // SwiftPM checks the directory itself before deciding whether to descend.
                    if root.is_some_and(|root| swift_resource_excluded(root, &path, &target.exclude)) {
                        return;
                    }
                    owners.entry(path).or_default().push(ResourceOwner {
                        members: members.iter().copied().collect(),
                        root,
                        excluded: if resource.copies_whole {
                            &[]
                        } else {
                            &target.exclude
                        },
                    });
                });
            }
        }
    }
    if owners.is_empty() {
        return;
    }
    for file in candidates {
        for owner in file
            .ancestors()
            .filter_map(|path| owners.get(path))
            .flatten()
        {
            if owner
                .root
                .is_some_and(|root| swift_resource_excluded(root, file, owner.excluded))
            {
                continue;
            }
            for reader in &owner.members {
                push_file_edges(
                    edges,
                    reader,
                    [file],
                    EdgeKind::SwiftPackageDependency,
                    interner,
                );
            }
        }
    }
}

fn for_each_resource_path<'a>(
    target: &'a crate::codebase::swift::SwiftTargetFacts,
    resource: &crate::codebase::swift::SwiftResource,
    mut visit: impl FnMut(PathBuf, Option<&'a std::path::Path>),
) {
    match &resource.path {
        crate::codebase::swift::SwiftResourcePath::Resolved(path) => visit(path.clone(), None),
        crate::codebase::swift::SwiftResourcePath::Declared(declared) => {
            for root in &target.roots {
                let path = no_mistakes_invocation::RepoPath::resolve_os_path(root, declared);
                visit(path, Some(root));
            }
        }
    }
}

fn swift_resource_excluded(root: &Path, file: &Path, excluded: &[PathBuf]) -> bool {
    file.strip_prefix(root)
        .is_ok_and(|relative| excluded.iter().any(|entry| relative.starts_with(entry)))
}

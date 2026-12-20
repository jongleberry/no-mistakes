use super::*;

fn empty_project_fixture_root() -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/codebase-analysis/dotnet-empty-project/fixture"),
    )
}

fn empty_dotnet_options(
    dotnet_projects: Vec<crate::codebase::dotnet::DotnetConfigProject>,
) -> GraphConfigOptions {
    GraphConfigOptions {
        assertion_owners: Vec::new(),
        route: Default::default(),
        queue: Default::default(),
        http_route: Default::default(),
        http_call: Default::default(),
        project_route_globset: None,
        http_client_helpers: Default::default(),
        test_filter: None,
        rewrites: Vec::new(),
        queue_project_factory_names: Vec::new(),
        dotnet_projects,
        swift_packages: Vec::new(),
        python_packages: Vec::new(),
        python_correspondence_source_directories: Vec::new(),
        go_modules: Vec::new(),
        rust_packages: Vec::new(),
        rails_apps: Vec::new(),
        php_apps: Vec::new(),
        php_framework: None,
        java_packages: Vec::new(),
        kotlin_packages: Vec::new(),
        elixir_apps: Vec::new(),
        dart_packages: Vec::new(),
        queue_enqueues: Vec::new(),
        queue_workers: Vec::new(),
        queue_cluster: None,
        queue_glob_clusters: HashMap::new(),
        trpc_routers: Vec::new(),
        terraform: Default::default(),
        ci: crate::config::v2::schema::CiConfig::default(),
    }
}

fn assert_empty_project_edges(root: &Path, edges: &[Edge]) {
    let app = root.join("src/App/App.csproj");
    let core = root.join("src/Core/Core.csproj");
    let central = root.join("Directory.Packages.props");
    let lock = root.join("src/App/packages.lock.json");
    let common_props = root.join("shared/common.props");
    let unconfigured = root.join("src/Unconfigured/Unconfigured.csproj");
    let unused_props = root.join("shared/unused.props");

    for (from, to) in [
        (&app, &core),
        (&app, &central),
        (&app, &lock),
        (&core, &central),
        (&central, &common_props),
    ] {
        assert!(
            edges.contains(&(
                NodeId::file(from.clone()),
                NodeId::file(to.clone()),
                EdgeKind::DotnetProjectDependency,
            )),
            "expected edge {} -> {}",
            from.display(),
            to.display()
        );
    }

    for excluded in [&unconfigured, &unused_props] {
        assert!(
            edges
                .iter()
                .all(|(from, to, _)| from.as_file() != Some(excluded.as_path())
                    && to.as_file() != Some(excluded.as_path())),
            "did not expect edge touching {}",
            excluded.display()
        );
    }
}

#[test]
fn dotnet_edges_emit_project_relationships_when_no_csharp_files_exist() {
    let root = empty_project_fixture_root();
    let all_files = crate::codebase::ts_source::discover_files(&root, &[]);
    let config = crate::config::v2::load_v2_config(&root, None).expect("valid fixture config");
    let options = empty_dotnet_options(crate::codebase::dotnet::configured_projects(
        &root,
        &config.tests.dotnet,
    ));
    let sources = crate::codebase::ts_source::SourceStore::new(std::sync::Arc::new(
        crate::codebase::ts_source::FileInventory::from_paths(&all_files),
    ));
    let facts = crate::codebase::dotnet::collect_dotnet_facts_with_sources(
        &root,
        &all_files,
        &options.dotnet_projects,
        Some(&sources),
    );
    assert!(facts.files.is_empty());
    assert!(!facts.projects.is_empty());

    let interner = PathInterner::new();
    let prepared_edges = collect_dotnet_edges(
        &root,
        &all_files,
        Some(&options),
        Some(&facts),
        Some(&sources),
        &interner,
    );
    assert_empty_project_edges(&root, &prepared_edges);

    let owned_edges = collect_dotnet_edges(
        &root,
        &all_files,
        Some(&options),
        None,
        Some(&sources),
        &interner,
    );
    assert_empty_project_edges(&root, &owned_edges);
}

#[test]
fn dotnet_empty_project_dependents_and_dependencies_traverse_end_to_end() {
    use crate::codebase::dependencies::{collect_and_filter_entries, Direction, TraverseArgs};
    use clap::Parser;

    let root = empty_project_fixture_root();
    let traverse = |cmd: &str, direction: Direction, target: &str| -> BTreeSet<String> {
        let args = TraverseArgs::try_parse_from([cmd, "--root", root.to_str().unwrap(), target])
            .expect("valid traverse args");
        let mut timings = crate::codebase::timing::PhaseTimings::start();
        let result = collect_and_filter_entries(&args, direction, &root, &mut timings)
            .expect("traversal should succeed");
        result
            .file_paths()
            .map(|path| {
                no_mistakes_invocation::RepoPath::slash_os_display(
                    path.strip_prefix(&root).unwrap_or(path),
                )
            })
            .collect()
    };

    assert_eq!(
        traverse("dependents", Direction::Dependents, "src/Core/Core.csproj"),
        BTreeSet::from(["src/App/App.csproj".to_string()])
    );
    assert_eq!(
        traverse("dependents", Direction::Dependents, "shared/common.props"),
        BTreeSet::from([
            "Directory.Packages.props".to_string(),
            "src/App/App.csproj".to_string(),
            "src/Core/Core.csproj".to_string(),
        ])
    );
    assert_eq!(
        traverse(
            "dependents",
            Direction::Dependents,
            "src/App/packages.lock.json"
        ),
        BTreeSet::from(["src/App/App.csproj".to_string()])
    );
    assert_eq!(
        traverse("dependencies", Direction::Deps, "src/App/App.csproj"),
        BTreeSet::from([
            "Directory.Packages.props".to_string(),
            "shared/common.props".to_string(),
            "src/App/packages.lock.json".to_string(),
            "src/Core/Core.csproj".to_string(),
        ])
    );
    assert!(traverse("dependents", Direction::Dependents, "shared/unused.props").is_empty());
    assert!(traverse(
        "dependencies",
        Direction::Deps,
        "src/Unconfigured/Unconfigured.csproj"
    )
    .is_empty());
}

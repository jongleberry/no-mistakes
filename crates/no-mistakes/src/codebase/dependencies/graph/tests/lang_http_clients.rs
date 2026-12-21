#[test]
fn dotnet_only_edge_plan_omits_http_calls() {
    let root = lang_fixture("http-clients");
    let files = lang_files(&root);
    let options = GraphConfigOptions {
        dotnet_projects: vec![crate::codebase::dotnet::DotnetConfigProject {
            name: "api".to_string(),
            project: "dotnet/Api.csproj".to_string(),
            include: Vec::new(),
            exclude: Vec::new(),
            test: false,
        }],
        ..Default::default()
    };
    let edges = collect_dotnet_edges_with_diagnostics(
        &root,
        &files,
        Some(&options),
        None,
        None,
        &PathInterner::default(),
    )
    .0;
    assert!(edges.iter().all(|(_, _, kind)| *kind != EdgeKind::HttpCall));
}

#[test]
fn http_target_globs_apply_to_routes_but_not_to_clients() {
    let root = lang_fixture("http-clients");
    let caller = root.join("python/client.py");
    let included = root.join("go/routes.go");
    let excluded = root.join("dotnet/Routes.cs");
    let calls = ["/users".to_string()];
    let routes = [("/users".to_string(), "ListUsers".to_string())];
    let files = [
        HttpClientFile {
            path: &caller,
            calls: &calls,
            call_facts: &[],
            routes: &[],
            route_facts: &[],
        },
        HttpClientFile {
            path: &included,
            calls: &[],
            call_facts: &[],
            routes: &routes,
            route_facts: &[],
        },
        HttpClientFile {
            path: &excluded,
            calls: &[],
            call_facts: &[],
            routes: &routes,
            route_facts: &[],
        },
    ];
    let options = GraphConfigOptions {
        project_route_globset: compile_project_route_globset(&["go/**".to_string()]),
        ..Default::default()
    };
    let interner = PathInterner::default();
    assert_eq!(
        http_edges_for_client_files(&files, &interner, |path| {
            route_file_allowed(&root, path, &options)
        }),
        [(
            NodeId::file_in(&interner, &caller),
            NodeId::file_in(&interner, &included),
            EdgeKind::HttpCall,
        )]
    );
}

#[test]
fn dotnet_project_diagnostics_report_xml_skipped_and_unresolved_references() {
    let mut facts = crate::codebase::dotnet::DotnetFactMap::default();
    let project_path = PathBuf::from("/repo/src/App/App.csproj");
    facts.projects.insert(
        project_path.clone(),
        crate::codebase::dotnet::DotnetProjectFacts {
            project_path: project_path.clone(),
            xml_error: Some("unexpected EOF".to_string()),
            skipped_imports: ["Skipped MSBuild import `missing.props`".to_string()]
                .into_iter()
                .collect(),
            unresolved_package_references: ["$(DynamicPkg)".to_string()].into_iter().collect(),
            unresolved_project_references: ["$(DynamicProj)".to_string()].into_iter().collect(),
            ..Default::default()
        },
    );
    let diagnostics = dotnet_project_diagnostics(&facts);
    let messages: Vec<&str> = diagnostics.iter().map(|d| d.message.as_str()).collect();
    assert_eq!(diagnostics.len(), 4);
    assert!(diagnostics.iter().all(|d| d.path == project_path));
    assert!(messages
        .iter()
        .any(|m| m.contains("malformed MSBuild XML: unexpected EOF")));
    assert!(messages
        .iter()
        .any(|m| m.contains("Skipped MSBuild import `missing.props`")));
    assert!(messages
        .iter()
        .any(|m| m.contains("PackageReference Include `$(DynamicPkg)`")));
    assert!(messages
        .iter()
        .any(|m| m.contains("ProjectReference Include `$(DynamicProj)`")));
}

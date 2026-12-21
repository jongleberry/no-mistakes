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

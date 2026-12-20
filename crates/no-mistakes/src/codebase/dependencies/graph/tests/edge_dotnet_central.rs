use super::*;
use std::path::PathBuf;

#[test]
fn dotnet_msbuild_imports_follow_non_ancestor_and_differently_named_chains() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/codebase-analysis/dotnet-msbuild-imports/fixture"),
    );
    let all_files = crate::codebase::ts_source::discover_files(&root, &[]);
    let config = crate::config::v2::load_v2_config(&root, None).unwrap();
    let mut options = super::dotnet_edges::empty_options();
    options.dotnet_projects =
        crate::codebase::dotnet::configured_projects(&root, &config.tests.dotnet);

    let edges = collect_dotnet_edges(
        &root,
        &all_files,
        Some(&options),
        None,
        None,
        &crate::codebase::analysis_session::PathInterner::new(),
    );

    let web_csproj = root.join("apps/WebApp/WebApp.csproj");
    let web_central = root.join("apps/WebApp/Directory.Packages.props");
    let unrelated_csproj = root.join("apps/Unrelated/Unrelated.csproj");
    let unrelated_central = root.join("apps/Unrelated/Directory.Packages.props");
    let unrelated_sdk_props = root.join("apps/Unrelated/Sdk.props");
    let versions_props = root.join("shared/versions.props");
    let base_props = root.join("shared/base.props");
    let common_targets = root.join("shared/common.targets");
    let unused_props = root.join("shared/unused.props");

    assert!(edges.contains(&(
        NodeId::file(web_central.clone()),
        NodeId::file(versions_props.clone()),
        EdgeKind::DotnetProjectDependency,
    )));
    assert!(edges.contains(&(
        NodeId::file(versions_props.clone()),
        NodeId::file(base_props.clone()),
        EdgeKind::DotnetProjectDependency,
    )));
    assert!(edges.contains(&(
        NodeId::file(web_csproj),
        NodeId::file(common_targets),
        EdgeKind::DotnetProjectDependency,
    )));

    // Counter-fixtures: commented imports, Sdk="..." imports, and unreferenced props.
    assert!(!edges.contains(&(
        NodeId::file(unrelated_central),
        NodeId::file(versions_props),
        EdgeKind::DotnetProjectDependency,
    )));
    assert!(!edges.contains(&(
        NodeId::file(unrelated_csproj),
        NodeId::file(unrelated_sdk_props),
        EdgeKind::DotnetProjectDependency,
    )));
    let unused_node = NodeId::file(unused_props);
    assert!(edges
        .iter()
        .all(|(from, to, _)| from != &unused_node && to != &unused_node));

    let mut empty_edges = Vec::new();
    collect_dotnet_central_import_edges(
        &crate::codebase::dotnet::DotnetFactMap::default(),
        &all_files,
        None,
        &mut empty_edges,
        &crate::codebase::analysis_session::PathInterner::new(),
    );
    assert!(empty_edges.is_empty());
}

use super::build_combined_output_globset;
use std::path::PathBuf;

#[test]
fn empty_declarations_build_no_combined_output_globset() {
    assert!(build_combined_output_globset(&[]).is_none());
}

#[test]
fn gitignored_declared_outputs_link_unresolved_importers_and_skip_near_misses() {
    let fixture =
        crate::test_support::materialize_gitignore_fixture("generated-sources-gitignored");
    crate::test_support::git_init(fixture.path());
    crate::test_support::git_add_all(fixture.path());
    let root = crate::codebase::ts_resolver::normalize_path(fixture.path());

    let graphql_deps = crate::codebase::dependencies::run_json(
        crate::codebase::dependencies::TraverseArgs {
            files: vec![PathBuf::from("src/queries/user.graphql")],
            root: Some(root.clone()),
            ..Default::default()
        },
        crate::codebase::dependencies::Direction::Dependents,
    )
    .unwrap();
    let graphql_val: serde_json::Value = serde_json::from_str(&graphql_deps).unwrap();
    let graphql_paths: Vec<&str> = graphql_val["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|entry| entry["path"].as_str())
        .collect();
    assert!(
        graphql_paths.contains(&"src/user-service.ts"),
        "{graphql_val}"
    );
    assert!(
        graphql_paths.contains(&"src/user-service.test.ts"),
        "{graphql_val}"
    );
    assert!(
        !graphql_paths.contains(&"src/near-misses.ts"),
        "{graphql_val}"
    );
    assert!(
        !graphql_paths.contains(&"src/near-misses.test.ts"),
        "{graphql_val}"
    );

    let route_deps = crate::codebase::dependencies::run_json(
        crate::codebase::dependencies::TraverseArgs {
            files: vec![PathBuf::from("src/routes/about.tsx")],
            root: Some(root.clone()),
            ..Default::default()
        },
        crate::codebase::dependencies::Direction::Dependents,
    )
    .unwrap();
    let route_val: serde_json::Value = serde_json::from_str(&route_deps).unwrap();
    let route_paths: Vec<&str> = route_val["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|entry| entry["path"].as_str())
        .collect();
    assert!(route_paths.contains(&"src/user-service.ts"), "{route_val}");
    assert!(
        route_paths.contains(&"src/user-service.test.ts"),
        "{route_val}"
    );
    assert!(route_paths.contains(&"e2e/router.spec.ts"), "{route_val}");
    assert!(!route_paths.contains(&"src/near-misses.ts"), "{route_val}");

    let workspace_deps = crate::codebase::dependencies::run_json(
        crate::codebase::dependencies::TraverseArgs {
            files: vec![PathBuf::from("packages/gql/schema.graphql")],
            root: Some(root.clone()),
            ..Default::default()
        },
        crate::codebase::dependencies::Direction::Dependents,
    )
    .unwrap();
    let workspace_val: serde_json::Value = serde_json::from_str(&workspace_deps).unwrap();
    let workspace_paths: Vec<&str> = workspace_val["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|entry| entry["path"].as_str())
        .collect();
    assert!(
        workspace_paths.contains(&"src/user-service.ts"),
        "{workspace_val}"
    );
    assert!(
        workspace_paths.contains(&"src/user-service.test.ts"),
        "{workspace_val}"
    );

    let forward = crate::codebase::dependencies::run_json(
        crate::codebase::dependencies::TraverseArgs {
            files: vec![PathBuf::from("src/user-service.ts")],
            root: Some(root),
            relationships: vec![crate::codebase::dependencies::RelationshipArg::GeneratedSource],
            ..Default::default()
        },
        crate::codebase::dependencies::Direction::Deps,
    )
    .unwrap();
    let forward_val: serde_json::Value = serde_json::from_str(&forward).unwrap();
    let forward_paths: Vec<&str> = forward_val["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|entry| entry["path"].as_str())
        .collect();
    for expected in [
        "schema.graphql",
        "src/queries/user.graphql",
        "dts.schema",
        "src/routes/about.tsx",
        "packages/gql/schema.graphql",
    ] {
        assert!(
            forward_paths.contains(&expected),
            "missing {expected}: {forward_val}"
        );
    }
}

#[test]
fn node16_commonjs_workspace_exports_follow_require_condition_for_gitignored_outputs() {
    let fixture =
        crate::test_support::materialize_gitignore_fixture("generated-sources-node16-cjs");
    crate::test_support::git_init(fixture.path());
    crate::test_support::git_add_all(fixture.path());
    let root = crate::codebase::ts_resolver::normalize_path(fixture.path());

    let cjs_deps = crate::codebase::dependencies::run_json(
        crate::codebase::dependencies::TraverseArgs {
            files: vec![PathBuf::from("packages/dual/cjs.schema")],
            root: Some(root.clone()),
            ..Default::default()
        },
        crate::codebase::dependencies::Direction::Dependents,
    )
    .unwrap();
    let cjs_val: serde_json::Value = serde_json::from_str(&cjs_deps).unwrap();
    let cjs_paths: Vec<&str> = cjs_val["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|entry| entry["path"].as_str())
        .collect();
    assert_eq!(cjs_paths, ["src/cjs-reader.ts"], "{cjs_val}");

    let esm_deps = crate::codebase::dependencies::run_json(
        crate::codebase::dependencies::TraverseArgs {
            files: vec![PathBuf::from("packages/dual/esm.schema")],
            root: Some(root),
            ..Default::default()
        },
        crate::codebase::dependencies::Direction::Dependents,
    )
    .unwrap();
    let esm_val: serde_json::Value = serde_json::from_str(&esm_deps).unwrap();
    let esm_paths: Vec<&str> = esm_val["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|entry| entry["path"].as_str())
        .collect();
    assert_eq!(esm_paths, ["src/esm-reader.mts"], "{esm_val}");
}

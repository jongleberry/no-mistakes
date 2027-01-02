use super::{collect_generated_source_edges, EdgeKind, GraphFiles, NodeId, PathInterner};
use std::path::PathBuf;

fn generated_fixture(name: &str) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/generated-sources")
            .join(name),
    )
}

#[test]
fn generated_sources_openapi_dependents_and_dependencies_follow_edge() {
    let root = generated_fixture("openapi");
    let dependents = crate::codebase::dependencies::run_json(
        crate::codebase::dependencies::TraverseArgs {
            files: vec![PathBuf::from("api.yaml")],
            root: Some(root.clone()),
            ..Default::default()
        },
        crate::codebase::dependencies::Direction::Dependents,
    )
    .unwrap();
    let value: serde_json::Value = serde_json::from_str(&dependents).unwrap();
    let paths: Vec<&str> = value["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|entry| entry["path"].as_str())
        .collect();
    assert!(paths.contains(&"client.d.ts"), "{value}");
    assert!(paths.contains(&"menu.test.ts"), "{value}");
    let client = value["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["path"] == "client.d.ts")
        .unwrap();
    assert_eq!(client["via"], serde_json::json!(["generated-source"]));

    let redocly_dependents = crate::codebase::dependencies::run_json(
        crate::codebase::dependencies::TraverseArgs {
            files: vec![PathBuf::from("redocly.yaml")],
            root: Some(root.clone()),
            ..Default::default()
        },
        crate::codebase::dependencies::Direction::Dependents,
    )
    .unwrap();
    let redocly_value: serde_json::Value = serde_json::from_str(&redocly_dependents).unwrap();
    let redocly_paths: Vec<&str> = redocly_value["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|entry| entry["path"].as_str())
        .collect();
    assert!(redocly_paths.contains(&"client.d.ts"), "{redocly_value}");
    assert!(redocly_paths.contains(&"menu.test.ts"), "{redocly_value}");

    let deps = crate::codebase::dependencies::run_json(
        crate::codebase::dependencies::TraverseArgs {
            files: vec![PathBuf::from("client.d.ts")],
            root: Some(root),
            relationships: vec![crate::codebase::dependencies::RelationshipArg::GeneratedSource],
            ..Default::default()
        },
        crate::codebase::dependencies::Direction::Deps,
    )
    .unwrap();
    let deps_value: serde_json::Value = serde_json::from_str(&deps).unwrap();
    let deps_paths: Vec<&str> = deps_value["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|entry| entry["path"].as_str())
        .collect();
    assert!(deps_paths.contains(&"api.yaml"), "{deps_value}");
    assert!(deps_paths.contains(&"redocly.yaml"), "{deps_value}");
}

#[test]
fn generated_sources_protobuf_dependents_follow_globs() {
    let root = generated_fixture("protobuf");
    let dependents = crate::codebase::dependencies::run_json(
        crate::codebase::dependencies::TraverseArgs {
            files: vec![PathBuf::from("proto/cup.proto")],
            root: Some(root),
            ..Default::default()
        },
        crate::codebase::dependencies::Direction::Dependents,
    )
    .unwrap();
    let value: serde_json::Value = serde_json::from_str(&dependents).unwrap();
    let paths: Vec<&str> = value["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|entry| entry["path"].as_str())
        .collect();
    assert!(paths.contains(&"gen/cup_pb.ts"), "{value}");
    assert!(paths.contains(&"brew.ts"), "{value}");
    assert!(paths.contains(&"brew.test.ts"), "{value}");
}

#[test]
fn generated_sources_invalid_config_fails_dependents() {
    let root = generated_fixture("invalid-config");
    let err = crate::codebase::dependencies::run_json(
        crate::codebase::dependencies::TraverseArgs {
            files: vec![PathBuf::from("index.ts")],
            root: Some(root),
            ..Default::default()
        },
        crate::codebase::dependencies::Direction::Dependents,
    )
    .unwrap_err()
    .to_string();
    assert!(
        err.contains("generatedSources[0].inputs must list at least one"),
        "{err}"
    );
}

#[test]
fn overlapping_file_inventories_emit_one_edge_for_an_unmarked_output() {
    let root = generated_fixture("declared-no-marker");
    let config = crate::config::v2::load_v2_config(&root, None).unwrap();
    let input = root.join("schema.json");
    let output = root.join("types.ts");
    let files = GraphFiles::from_files(vec![input.clone(), output.clone()]);
    let interner = PathInterner::new();

    let edges =
        collect_generated_source_edges(&root, &config.generated_sources, &files, None, &interner);

    assert_eq!(
        edges,
        [(
            NodeId::file_in(&interner, output),
            NodeId::file_in(&interner, input),
            EdgeKind::GeneratedSource,
        )]
    );
}

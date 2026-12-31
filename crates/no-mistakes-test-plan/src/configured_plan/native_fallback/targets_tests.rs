use super::targets::swift_manifest_fallback_tests;
use super::tests::is_native_source_or_project_change;
use super::*;

#[test]
fn native_fallback_recognizes_slnx_and_versioned_swift_manifests() {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/dotnet-graph-gaps/fixture"),
    );
    let mut config = NoMistakesConfig::default();
    config
        .tests
        .dotnet
        .solutions
        .push("Workspace.slnx".to_string());
    assert!(is_native_source_or_project_change(
        TestFramework::Dotnet,
        &root,
        &config,
        "Workspace.slnx",
        &test_store()
    ));
    assert!(is_native_source_or_project_change(
        TestFramework::Swift,
        &root,
        &config,
        "pkg/Package@swift-6.0.swift",
        &test_store()
    ));

    let test_file = root.join("tests/App.Tests/ServiceTests.cs");
    let mut discovered = DiscoveredTests::default();
    discovered.tests = vec![test_file.clone()];
    discovered.targets_by_path = BTreeMap::from([(
        test_file.clone(),
        vec![
            no_mistakes_core::codebase::test_discovery::TestExecutionTarget {
                cwd: None,
                runner: "dotnet".to_string(),
                config: Some("tests/App.Tests/App.Tests.csproj".to_string()),
                workspace: false,
                project: Some("App.Tests".to_string()),
                base_command: vec!["dotnet".to_string(), "test".to_string()],
                runner_args: Vec::new(),
            },
        ],
    )]);
    let slnx_fallback = dotnet::solution_fallback_tests(
        &root,
        &root.join("Workspace.slnx"),
        std::slice::from_ref(&test_file),
        &discovered,
    );
    assert_eq!(slnx_fallback.files, vec![test_file]);

    let swift_test = root.join("pkg/Tests/AppTests/AppTests.swift");
    let mut swift_discovered = DiscoveredTests::default();
    swift_discovered.tests = vec![swift_test.clone()];
    swift_discovered.targets_by_path = BTreeMap::from([(
        swift_test.clone(),
        vec![
            no_mistakes_core::codebase::test_discovery::TestExecutionTarget {
                cwd: None,
                runner: "swift".to_string(),
                config: Some("pkg".to_string()),
                workspace: false,
                project: Some("AppTests".to_string()),
                base_command: vec!["swift".to_string(), "test".to_string()],
                runner_args: Vec::new(),
            },
        ],
    )]);
    assert_eq!(
        swift_manifest_fallback_tests(
            &root,
            &root.join("pkg/Package@swift-6.0.swift"),
            std::slice::from_ref(&swift_test),
            &swift_discovered,
        ),
        vec![swift_test]
    );
}

fn test_store() -> no_mistakes_core::codebase::ts_source::SourceStore {
    no_mistakes_core::codebase::ts_source::SourceStore::new(std::sync::Arc::new(
        no_mistakes_core::codebase::ts_source::FileInventory::from_paths(&[]),
    ))
}

use super::{fixture, run, stdout};

fn plan_input(root: &std::path::Path, changed: &str) -> serde_json::Value {
    let output = run(&[
        "test",
        "plan",
        "dotnet",
        "--full-suite-threshold=off",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        changed,
        "--json",
    ]);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_str(&stdout(&output)).unwrap()
}

fn assert_selects_generated_text_tests(plan: &serde_json::Value) {
    assert_eq!(plan["fallback_triggered"], false, "{plan:?}");
    let selected: Vec<&str> = plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap())
        .collect();
    assert_eq!(
        selected,
        vec![
            "input-app/tests/Shell.Tests/GeneratedTextTests.cs",
            "input-app/tests/Shell.Tests/UnrelatedTests.cs",
        ],
        "{plan:?}"
    );
}

#[test]
fn additional_files_and_xaml_select_dependent_dotnet_tests() {
    let root = fixture("dotnet-build-inputs");
    for changed in [
        "input-app/src/Shell/messages.txt",
        "input-app/src/Shell/Views/GreetingView.xaml",
    ] {
        assert_selects_generated_text_tests(&plan_input(&root, changed));
    }
}

#[test]
fn additional_file_edges_reach_dependents_and_impacted_checks() {
    let root = fixture("dotnet-build-inputs");
    let changed = "input-app/src/Shell/messages.txt";
    let dependents = run(&[
        "dependents",
        changed,
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(
        dependents.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&dependents.stderr)
    );
    let dependents: serde_json::Value = serde_json::from_str(&stdout(&dependents)).unwrap();
    assert!(dependents["files"]
        .as_array()
        .unwrap()
        .iter()
        .any(|file| { file["path"] == "input-app/tests/Shell.Tests/GeneratedTextTests.cs" }));

    let checks = run(&[
        "impacted-checks",
        changed,
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(
        checks.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&checks.stderr)
    );
    let checks: serde_json::Value = serde_json::from_str(&stdout(&checks)).unwrap();
    assert!(checks["checks"].as_array().unwrap().iter().any(|check| {
        check["files"]
            .as_array()
            .unwrap()
            .iter()
            .any(|file| file.as_str() == Some("input-app/tests/Shell.Tests/GeneratedTextTests.cs"))
    }));
}

#[test]
fn deleted_build_inputs_select_dotnet_tests() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/dotnet-input-owners");
    for changed in ["Wpf.Tests/deleted.json", "Wpf.Tests/Views/Deleted.xaml"] {
        let plan = plan_input(&root, changed);
        assert_eq!(plan["fallback_triggered"], false, "{plan}");
        assert_eq!(
            plan["selected_tests"][0]["test_file"], "Wpf.Tests/WpfTests.cs",
            "{plan}"
        );
        assert_eq!(plan["selected_tests"].as_array().unwrap().len(), 1);
    }
    let removed = plan_input(&root, "Wpf.Tests/Views/Removed.xaml");
    assert!(
        removed["selected_tests"].as_array().unwrap().is_empty(),
        "{removed}"
    );
    let configured = fixture("dotnet-build-inputs");
    assert_selects_generated_text_tests(&plan_input(
        &configured,
        "input-app/src/Shell/Views/Deleted.xaml",
    ));
}

#[test]
fn deleted_linked_compile_selects_only_the_including_test_project() {
    let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/dotnet-deleted-link");
    let fixture = crate::git_tracked_rule::materialize_tracked(&source);
    let root = fixture.path();
    let changed = "Shared/Deleted.cs";
    std::fs::remove_file(root.join(changed)).unwrap();

    let plan = plan_input(root, changed);
    assert_eq!(plan["fallback_triggered"], false);
    assert_eq!(
        plan["selected_tests"].as_array().unwrap().len(),
        1,
        "{plan}"
    );
    assert_eq!(
        plan["selected_tests"][0]["test_file"],
        "Checks/ReaderTests.cs"
    );
    let removed = plan_input(root, "Shared/Removed.cs");
    assert!(
        removed["selected_tests"].as_array().unwrap().is_empty(),
        "{removed}"
    );

    let output = run(&[
        "impacted-checks",
        changed,
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(output.status.success(), "{output:?}");
    let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(report["checks"].as_array().unwrap().len(), 1, "{report}");
    assert_eq!(
        report["checks"][0]["files"],
        serde_json::json!(["Checks/ReaderTests.cs"])
    );
}

fn linked_files(plan: &serde_json::Value) -> std::collections::BTreeSet<&str> {
    plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap())
        .collect()
}

#[test]
fn conditional_project_keeps_trigger_and_graph_selection() {
    for name in ["Image.Tests", "Direct.Tests"] {
        let workspace = super::saved_fixture::materialize_path(&fixture("dotnet-linked-input"));
        let root = workspace.path();
        super::git_init(root);
        let changed = format!("{name}/{name}.csproj");
        std::fs::copy(root.join(format!("{name}.xml")), root.join(&changed)).unwrap();
        let plan = super::semantic_plan(root, &changed, false);
        assert!(
            plan["warnings"]
                .as_array()
                .unwrap()
                .iter()
                .any(|warning| warning["type"] == "dotnet-dependency-unsupported-dynamic"),
            "{plan}"
        );
        let files = linked_files(&plan);
        assert_eq!(plan["fallback_triggered"], name == "Image.Tests", "{plan}");
        assert!(files.contains("Direct.Tests/DirectTests.cs"));
        assert!(files.contains("Dependent.Tests/DependentTests.cs"));
        assert_eq!(
            files.contains("Image.Tests/ImageTests.cs"),
            name == "Image.Tests"
        );
    }
}

#[test]
fn linked_input_respects_project_references_and_source_edits() {
    let root = fixture("dotnet-linked-input");
    let input = plan_input(&root, "App/View.xaml");
    assert_eq!(
        linked_files(&input),
        std::collections::BTreeSet::from([
            "Direct.Tests/DirectTests.cs",
            "Indirect.Tests/IndirectTests.cs",
            "Dependent.Tests/DependentTests.cs",
        ])
    );
    let source = plan_input(&root, "App/Image.cs");
    let files = linked_files(&source);
    assert!(files.is_superset(&linked_files(&input)));
    assert!(files.contains("Image.Tests/ImageTests.cs"));
}

#[test]
fn project_input_keeps_consumers() {
    let workspace = super::saved_fixture::materialize_path(&fixture("dotnet-project-consumers"));
    let root = workspace.path();
    super::git_init(root);
    let changed = "App/App.csproj";
    std::fs::copy(root.join("changed.xml"), root.join(changed)).unwrap();
    let plan = super::semantic_plan(root, changed, false);
    assert_eq!(
        linked_files(&plan),
        std::collections::BTreeSet::from(["CopyTests/CopyTests.cs", "EmbedTests/EmbedTests.cs"]),
        "{plan}"
    );
}

#[test]
fn project_input_keeps_incomplete_scopes() {
    let root = fixture("dotnet-incomplete-references");
    let plan = plan_input(&root, "App/View.xaml");
    let files = linked_files(&plan);
    for test in ["ReferenceTests", "SkippedTests", "BrokenTests"] {
        assert!(
            files.contains(format!("{test}/{test}.cs").as_str()),
            "{plan}"
        );
    }
    assert!(!files.contains("LinkTests/LinkTests.cs"), "{plan}");
}

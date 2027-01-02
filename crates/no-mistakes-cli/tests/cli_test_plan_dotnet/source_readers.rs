use crate::common::{run, stdout};
use std::path::Path;

fn fixture_root(name: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan")
        .join(name)
}

fn plan_json(framework: &str, root: &Path, changed: &str) -> serde_json::Value {
    let output = run(&[
        "tests",
        "plan",
        framework,
        "--root",
        root.to_str().unwrap(),
        "--environment",
        "ci",
        "--changed-file",
        changed,
        "--full-suite-threshold",
        "off",
        "--format",
        "json",
    ]);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_str(&stdout(&output)).unwrap()
}

fn selected_files(plan: &serde_json::Value) -> Vec<&str> {
    plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["test_file"].as_str().unwrap())
        .collect()
}

fn assert_has_resource_reason(plan: &serde_json::Value, test_file: &str) {
    let entry = plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["test_file"] == test_file)
        .unwrap_or_else(|| panic!("missing {test_file} in {plan}"));
    assert!(
        entry["reasons"].as_array().unwrap().iter().any(|reason| {
            reason["via"]
                .as_array()
                .unwrap()
                .iter()
                .any(|edge| edge == "resource")
        }),
        "expected resource reason for {test_file}: {entry}"
    );
}

#[test]
fn dotnet_source_readers_select_only_tests_reading_changed_file() {
    let root = fixture_root("dotnet-source-readers");
    let xaml = plan_json("dotnet", &root, "App/Pages/BannerPage.xaml");
    assert_eq!(xaml["fallback_triggered"], false, "{xaml}");
    assert_eq!(
        selected_files(&xaml),
        vec![
            "App.Tests/BannerSourceTests.cs",
            "Core.Tests/BannerBindingTests.cs",
        ],
        "{xaml}"
    );
    assert_has_resource_reason(&xaml, "App.Tests/BannerSourceTests.cs");
    assert_has_resource_reason(&xaml, "Core.Tests/BannerBindingTests.cs");

    let cs = plan_json("dotnet", &root, "App/Pages/BannerPage.xaml.cs");
    assert_eq!(cs["fallback_triggered"], false, "{cs}");
    assert_eq!(
        selected_files(&cs),
        vec!["App.Tests/BannerSourceTests.cs"],
        "{cs}"
    );
    assert_has_resource_reason(&cs, "App.Tests/BannerSourceTests.cs");

    let deps = run(&[
        "dependents",
        "App/Pages/BannerPage.xaml",
        "--root",
        root.to_str().unwrap(),
        "--relationship",
        "resource",
        "--format",
        "json",
    ]);
    assert!(deps.status.success(), "{deps:?}");
    let report: serde_json::Value = serde_json::from_str(&stdout(&deps)).unwrap();
    let files: Vec<&str> = report["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["path"].as_str().unwrap())
        .collect();
    assert_eq!(
        files,
        vec![
            "App.Tests/BannerSourceTests.cs",
            "Core.Tests/BannerBindingTests.cs",
        ],
        "{report}"
    );
}

#[test]
fn swift_source_readers_select_only_tests_reading_changed_file() {
    let root = fixture_root("swift-source-readers");
    let routing = plan_json("swift", &root, "apps/shell/Routing.swift");
    assert_eq!(routing["fallback_triggered"], false, "{routing}");
    assert_eq!(
        selected_files(&routing),
        vec!["packages/ui/Tests/UITests/RoutingSourceTests.swift"],
        "{routing}"
    );
    assert_has_resource_reason(
        &routing,
        "packages/ui/Tests/UITests/RoutingSourceTests.swift",
    );

    let banner = plan_json("swift", &root, "packages/ui/Sources/UI/Banner.swift");
    assert_eq!(banner["fallback_triggered"], false, "{banner}");
    assert_eq!(
        selected_files(&banner),
        vec![
            "packages/ui/Tests/UITests/OtherSourceTests.swift",
            "packages/ui/Tests/UITests/RoutingSourceTests.swift",
        ],
        "{banner}"
    );
    assert_has_resource_reason(
        &banner,
        "packages/ui/Tests/UITests/RoutingSourceTests.swift",
    );

    let deps = run(&[
        "dependents",
        "apps/shell/Routing.swift",
        "--root",
        root.to_str().unwrap(),
        "--relationship",
        "resource",
        "--format",
        "json",
    ]);
    assert!(deps.status.success(), "{deps:?}");
    let report: serde_json::Value = serde_json::from_str(&stdout(&deps)).unwrap();
    let files: Vec<&str> = report["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["path"].as_str().unwrap())
        .collect();
    assert_eq!(
        files,
        vec!["packages/ui/Tests/UITests/RoutingSourceTests.swift"],
        "{report}"
    );
}

#[test]
fn swift_manifest_without_baseline_selects_own_target_tests() {
    let root = fixture_root("swift-manifest-target-edit");
    let plan = plan_json("swift", &root, "helpers/Package.swift");
    assert_eq!(plan["fallback_triggered"], false, "{plan}");
    assert_eq!(
        selected_files(&plan),
        vec!["helpers/Tests/HelpersTests/ProofTests.swift"],
        "{plan}"
    );
    assert_eq!(
        plan["incomplete"],
        serde_json::json!([{
            "kind": "dependency-baseline-missing",
            "files": ["helpers/Package.swift"]
        }]),
        "{plan}"
    );
}

#[test]
fn swift_local_url_reader_selects_only_reading_test() {
    let root = fixture_root("swift-local-url-reader");
    let plan = plan_json("swift", &root, "apps/shell/Routing.swift");
    assert_eq!(plan["fallback_triggered"], false, "{plan}");
    assert_eq!(
        selected_files(&plan),
        vec!["packages/ui/Tests/UITests/LocalUrlReaderTests.swift"],
        "{plan}"
    );
    assert_has_resource_reason(&plan, "packages/ui/Tests/UITests/LocalUrlReaderTests.swift");
}

#[test]
fn reader_arguments_mixed_rows_keep_the_original_slots() {
    let root = fixture_root("dotnet-reader-arguments");
    let plan = plan_json("dotnet", &root, "Views/Row.xaml");
    assert_eq!(
        selected_files(&plan),
        ["Reader.Tests/RowTests.cs"],
        "{plan}"
    );
    assert_has_resource_reason(&plan, "Reader.Tests/RowTests.cs");
}

#[test]
fn reader_arguments_swift_nested_data_keeps_the_path() {
    let root = fixture_root("swift-reader-arguments");
    let plan = plan_json("swift", &root, "Inputs/Wrapped.swift");
    let reader = "Readers/Tests/ReaderTests/ReadingTests.swift";
    assert_eq!(selected_files(&plan), [reader], "{plan}");
    assert_has_resource_reason(&plan, reader);
}

#[test]
fn reader_arguments_dotnet_bind_helpers_arrays_defaults_and_xml() {
    let root = fixture_root("dotnet-reader-arguments");
    for (page, reader) in [
        ("Nested", "Reader.Tests/HelperTests.cs"),
        ("Direct", "Reader.Tests/HelperTests.cs"),
        ("Omitted", "Reader.Tests/HelperTests.cs"),
        ("Array", "Reader.Tests/HelperTests.cs"),
        ("Named", "Reader.Tests/HelperTests.cs"),
        ("Params", "Reader.Tests/CaseTests.cs"),
        ("Default", "Reader.Tests/OptionalTests.cs"),
        ("Qualified", "Reader.Tests/DocumentTests.cs"),
        ("Implicit", "Reader.Tests/DocumentTests.cs"),
        ("Instance", "Reader.Tests/DocumentTests.cs"),
        ("Xml", "Reader.Tests/DocumentTests.cs"),
    ] {
        let plan = plan_json("dotnet", &root, &format!("Views/{page}.xaml"));
        assert_eq!(selected_files(&plan), [reader], "{plan}");
        assert_has_resource_reason(&plan, reader);
    }
}

#[test]
fn reader_arguments_dotnet_skip_labels_unrelated_load_and_coalescing() {
    let root = fixture_root("dotnet-reader-arguments");
    let plan = plan_json("dotnet", &root, "Views/Other.xaml");
    assert!(selected_files(&plan).is_empty(), "{plan}");
}

#[test]
fn reader_arguments_swift_foundation_and_throw() {
    let root = fixture_root("swift-reader-arguments");
    let reader = "Readers/Tests/ReaderTests/ReadingTests.swift";
    for changed in ["Inputs/Legacy.swift", "Inputs/Throw.swift"] {
        let plan = plan_json("swift", &root, changed);
        assert_eq!(selected_files(&plan), [reader], "{plan}");
        assert_has_resource_reason(&plan, reader);
    }
}

#[test]
fn reader_arguments_swift_skip_invisible_target_for_calls_and_delegates() {
    let root = fixture_root("swift-reader-arguments");
    let plan = plan_json("swift", &root, "Inputs/Other.swift");
    assert!(selected_files(&plan).is_empty(), "{plan}");
}

#[test]
fn reader_arguments_swift_omitted_defaults_and_labels() {
    let root = fixture_root("swift-reader-arguments");
    let reader = "Readers/Tests/ReaderTests/ReadingTests.swift";
    for changed in [
        "Inputs/Default.swift",
        "Inputs/Label.swift",
        "Inputs/Delegate.swift",
    ] {
        let plan = plan_json("swift", &root, changed);
        assert_eq!(selected_files(&plan), [reader], "{plan}");
        assert_has_resource_reason(&plan, reader);
    }
}

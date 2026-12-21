use serde_json::Value;
use std::path::PathBuf;
use std::process::{Command, Output};

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_no-mistakes"))
}

fn analysis_fixture(name: &str) -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis")
            .join(name)
            .join("fixture"),
    )
}

fn run(args: &[&str]) -> Output {
    Command::new(bin())
        .args(args)
        .output()
        .expect("no-mistakes should run")
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).expect("stdout should be utf8")
}

fn normalize(path: &str) -> String {
    path.replace('\\', "/")
}

#[test]
fn swift_graph_gaps_resolve_versioned_manifests_target_kinds_and_import_modifiers() {
    let root = analysis_fixture("swift-graph-gaps");
    let root_str = root.to_str().unwrap();

    let out = run(&[
        "dependencies",
        "Sources/App/App.swift",
        "--root",
        root_str,
        "--relationship",
        "swift",
        "--format",
        "json",
    ]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let json: Value = serde_json::from_str(&stdout(&out)).unwrap();
    let files = json["files"].as_array().unwrap();
    let entry = |path: &str| {
        files
            .iter()
            .find(|f| f["path"].as_str().is_some_and(|p| normalize(p) == path))
    };

    assert!(entry("Package.swift").is_some(), "{json:#}");
    assert!(entry("Package@swift-6.0.swift").is_some(), "{json:#}");
    let core = entry("Sources/Core/Core.swift").expect("Core.swift should be linked");
    assert!(
        core["via"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == "swift-import"),
        "Core should have swift-import via @_exported public import: {core:#}"
    );
    let clib = entry("Sources/CLib/shim.swift").expect("CLib systemLibrary should be linked");
    assert!(
        clib["via"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == "swift-import"),
        "CLib should have swift-import via backtick import: {clib:#}"
    );

    let deps_out = run(&[
        "dependents",
        "Package@swift-6.0.swift",
        "--root",
        root_str,
        "--relationship",
        "swift",
        "--format",
        "json",
    ]);
    assert!(
        deps_out.status.success(),
        "{}",
        String::from_utf8_lossy(&deps_out.stderr)
    );
    let deps_json: Value = serde_json::from_str(&stdout(&deps_out)).unwrap();
    assert!(
        deps_json["files"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["path"]
                .as_str()
                .is_some_and(|p| normalize(p) == "Sources/App/App.swift")),
        "{deps_json:#}"
    );

    let test_deps = run(&[
        "dependents",
        "Sources/App/App.swift",
        "--root",
        root_str,
        "--relationship",
        "swift",
        "--format",
        "json",
    ]);
    assert!(
        test_deps.status.success(),
        "{}",
        String::from_utf8_lossy(&test_deps.stderr)
    );
    let test_json: Value = serde_json::from_str(&stdout(&test_deps)).unwrap();
    let app_tests = test_json["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| {
            f["path"]
                .as_str()
                .is_some_and(|p| normalize(p) == "Tests/AppTests/AppTests.swift")
        })
        .expect("@testable import App should link AppTests.swift");
    assert!(
        app_tests["via"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == "swift-import"),
        "{app_tests:#}"
    );
}

#[test]
fn dotnet_graph_gaps_resolve_slnx_global_usings_build_props_and_packages() {
    let root = analysis_fixture("dotnet-graph-gaps");
    let root_str = root.to_str().unwrap();

    let props_out = run(&[
        "dependents",
        "Directory.Build.props",
        "--root",
        root_str,
        "--relationship",
        "dotnet",
        "--format",
        "json",
    ]);
    assert!(
        props_out.status.success(),
        "{}",
        String::from_utf8_lossy(&props_out.stderr)
    );
    let props_json: Value = serde_json::from_str(&stdout(&props_out)).unwrap();
    let props_paths: Vec<String> = props_json["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|f| f["path"].as_str().map(normalize))
        .collect();
    assert!(
        props_paths.iter().any(|p| p == "src/App/App.csproj"),
        "nested Import chain should reach App.csproj: {props_paths:?}"
    );
    assert!(
        props_paths.iter().any(|p| p == "src/Core/Core.csproj"),
        "root Directory.Build.props should reach Core.csproj: {props_paths:?}"
    );
    assert!(
        props_paths
            .iter()
            .all(|p| p != "src/NoProps/NoProps.csproj"),
        "ImportDirectoryBuildProps=false must stay excluded: {props_paths:?}"
    );

    let using_out = run(&[
        "dependencies",
        "src/App/Service.cs",
        "--root",
        root_str,
        "--relationship",
        "dotnet",
        "--format",
        "json",
    ]);
    assert!(
        using_out.status.success(),
        "{}",
        String::from_utf8_lossy(&using_out.stderr)
    );
    let using_json: Value = serde_json::from_str(&stdout(&using_out)).unwrap();
    let multi = using_json["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| {
            f["path"]
                .as_str()
                .is_some_and(|p| normalize(p) == "src/Core/MultiNamespace.cs")
        })
        .expect("global using and <Using> should reach MultiNamespace.cs");
    assert!(
        multi["via"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == "dotnet-using"),
        "{multi:#}"
    );

    let targets_out = run(&[
        "dependents",
        "Directory.Build.targets",
        "--root",
        root_str,
        "--relationship",
        "dotnet",
        "--format",
        "json",
    ]);
    assert!(
        targets_out.status.success(),
        "{}",
        String::from_utf8_lossy(&targets_out.stderr)
    );
    let targets_json: Value = serde_json::from_str(&stdout(&targets_out)).unwrap();
    let targets_paths: Vec<String> = targets_json["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|f| f["path"].as_str().map(normalize))
        .collect();
    assert!(targets_paths.iter().any(|p| p == "src/App/App.csproj"));
    assert!(targets_paths
        .iter()
        .all(|p| p != "src/NoProps/NoProps.csproj"));

    let pkg_out = run(&[
        "dependencies",
        "src/App/App.csproj",
        "--root",
        root_str,
        "--target-module",
        "Legacy.Json",
        "--relationship",
        "all",
        "--format",
        "json",
    ]);
    assert!(
        pkg_out.status.success(),
        "{}",
        String::from_utf8_lossy(&pkg_out.stderr)
    );
    let pkg_json: Value = serde_json::from_str(&stdout(&pkg_out)).unwrap();
    assert!(
        pkg_json["files"]
            .as_array()
            .unwrap()
            .iter()
            .any(|m| m["module"] == "Legacy.Json"),
        "{pkg_json:#}"
    );
}

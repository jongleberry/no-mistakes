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

#[test]
fn swift_versioned_manifest_toolchain_version_controls_targets_and_local_deps() {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/swift-versioned-manifests");
    let root = base.join("fixture");
    let root_str = root.to_str().unwrap();
    let default_cfg = base.join("configs/default.yml");
    let v6_cfg = base.join("configs/swift-6-0.yml");

    let without_tc = run(&[
        "swift",
        "test-targets",
        "Sources/Core/Core.swift",
        "--root",
        root_str,
        "--config",
        default_cfg.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(
        without_tc.status.success(),
        "{}",
        String::from_utf8_lossy(&without_tc.stderr)
    );
    let default_report: Value = serde_json::from_str(&stdout(&without_tc)).unwrap();
    let default_rows = default_report["testTargets"].as_array().unwrap();
    let default_targets: Vec<&str> = default_rows
        .iter()
        .filter_map(|r| r["target"].as_str())
        .collect();
    assert_eq!(default_targets, vec!["CoreTests"], "{default_report:#?}");
    assert_eq!(default_report["warnings"].as_array().unwrap().len(), 0);

    let with_v6 = run(&[
        "swift",
        "test-targets",
        "Sources/Core/Core.swift",
        "--root",
        root_str,
        "--config",
        v6_cfg.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(
        with_v6.status.success(),
        "{}",
        String::from_utf8_lossy(&with_v6.stderr)
    );
    let v6_report: Value = serde_json::from_str(&stdout(&with_v6)).unwrap();
    let v6_rows = v6_report["testTargets"].as_array().unwrap();
    let mut v6_targets: Vec<&str> = v6_rows
        .iter()
        .filter_map(|r| r["target"].as_str())
        .collect();
    v6_targets.sort_unstable();
    assert_eq!(
        v6_targets,
        vec!["CoreTests", "V6FeatureTests"],
        "{v6_report:#?}"
    );
    assert_eq!(v6_report["warnings"].as_array().unwrap().len(), 0);
}

fn native_reader_edges(relationships: &[&str]) -> std::collections::BTreeSet<(String, String)> {
    let root = analysis_fixture("native-reader-paths");
    let mut args = vec![
        "dependencies",
        "Checks/ReaderTests.cs",
        "ui/Tests/UITests/ThemeTests.swift",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ];
    for kind in relationships {
        args.extend(["--relationship", *kind]);
    }
    let out = run(&args);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let report: Value = serde_json::from_slice(&out.stdout).unwrap();
    let mut edges = std::collections::BTreeSet::new();
    for file in report["files"].as_array().unwrap() {
        for via in file["via"].as_array().unwrap() {
            edges.insert((
                normalize(file["path"].as_str().unwrap()),
                via.as_str().unwrap().to_owned(),
            ));
        }
    }
    edges
}

#[test]
fn native_reader_paths_follow_nested_sinks_ordered_lists_and_overloads() {
    let paths = [
        "data/direct.json",
        "data/doc.xml",
        "data/local.json",
        "data/one/two.json",
        "data/remote.json",
        "data/stream.json",
        "data/theme.json",
    ];
    assert_eq!(
        native_reader_edges(&["resource"]),
        paths
            .into_iter()
            .map(|path| (path.to_owned(), "resource".to_owned()))
            .collect()
    );
}

#[test]
fn native_reader_paths_preserve_both_languages_in_mixed_relationships() {
    let resources = native_reader_edges(&["resource"]);
    for (kind, via, target) in [
        ("swift", "swift-import", "ui/Sources/UI/Theme.swift"),
        ("dotnet", "dotnet-using", "Checks/Paths.cs"),
    ] {
        let native = native_reader_edges(&[kind]);
        assert!(
            native.contains(&(target.to_owned(), via.to_owned())),
            "{native:?}"
        );
        assert_eq!(
            native_reader_edges(&["resource", kind]),
            resources.union(&native).cloned().collect(),
            "{kind}"
        );
    }
}

#[test]
fn native_reader_paths_optional_foreach_keeps_both_resource_plans() {
    let root = analysis_fixture("native-reader-paths");
    for (changed, expected) in [
        ("data/fallback.json", "Checks/ExtraTests.cs"),
        ("data/sub/fallback.json", "Checks/ExtraTests.cs"),
        ("data/loop.json", "Checks/LoopTests.cs"),
        ("data/sub/loop.json", "Checks/LoopTests.cs"),
    ] {
        let out = run(&[
            "tests",
            "plan",
            "dotnet",
            "--root",
            root.to_str().unwrap(),
            "--changed-file",
            changed,
            "--json",
        ]);
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let plan: Value = serde_json::from_slice(&out.stdout).unwrap();
        let selected = &plan["selected_tests"][0];
        assert_eq!(selected["test_file"], expected, "{plan}");
        assert_eq!(
            selected["reasons"][0]["via"],
            serde_json::json!(["resource"]),
            "{plan}"
        );
        assert_eq!(plan["fallback_triggered"], false);
    }
}

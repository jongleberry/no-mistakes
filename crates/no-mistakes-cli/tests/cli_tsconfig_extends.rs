// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
//! Which bases in `extends` a config passed with `--tsconfig` gets its aliases from.

use std::path::PathBuf;
use std::process::Command;

/// The files that import `src/lib.ts`, and what the command writes to stderr.
fn dependents(tsconfig: Option<&str>) -> (String, String) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../no-mistakes/fixtures/ts-resolver/load-tsconfig-extends-dotted-stem");
    let mut command = Command::new(env!("CARGO_BIN_EXE_no-mistakes"));
    command
        .args(["dependents", "src/lib.ts", "--format", "paths"])
        .args(["--lock-timeout", "0"])
        .arg("--root")
        .arg(&root);
    if let Some(tsconfig) = tsconfig {
        command.arg("--tsconfig").arg(root.join(tsconfig));
    }
    let output = command.output().expect("no-mistakes binary should run");
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(output.status.success(), "{stderr}");
    (String::from_utf8(output.stdout).unwrap(), stderr)
}

#[test]
fn tsconfig_flag_follows_a_dotted_base_without_its_json_suffix() {
    let (found, _) = dependents(None);
    assert!(found.contains("src/app.ts"), "{found}");
    assert_eq!(dependents(Some("tsconfig.json")).0, found);
}

/// `tsc` reports such a base as not found (TS6053).
#[test]
fn tsconfig_flag_skips_a_base_named_with_config_dir_and_warns() {
    let (found, stderr) = dependents(Some("config-dir.json"));
    assert_eq!(found, "");
    assert!(
        stderr.contains("TypeScript does not expand ${configDir} in extends"),
        "{stderr}"
    );
}

#[test]
fn json_type_edge_respects_forced_config_and_inherited_override() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/napi/json-types");
    for (config, expected) in [
        ("tsconfig.json", true),
        ("off.json", false),
        ("implied.json", true),
        ("node16.json", false),
        ("nodenext.json", true),
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args(["dependencies", "inline.ts", "--json", "--tsconfig", config])
            .arg("--root")
            .arg(&root)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        let files = &report["files"];
        if expected {
            assert_eq!(
                files[0]["via"],
                serde_json::json!(["type-import"]),
                "{config}"
            );
            assert_eq!(files[0]["path"], "file.json");
        } else {
            assert_eq!(files, &serde_json::json!([]), "{config}");
        }
    }
}

fn config_graph_in(fixture: &str, command: &str, path: &str, depth: &str) -> serde_json::Value {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../no-mistakes/fixtures/ts-resolver")
        .join(fixture);
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args([
            command,
            path,
            "--depth",
            depth,
            "--format",
            "json",
            "--lock-timeout",
            "0",
        ])
        .arg("--root")
        .arg(root)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

fn config_graph(command: &str, path: &str, depth: &str) -> serde_json::Value {
    config_graph_in("config-links", command, path, depth)
}

#[test]
fn config_graph_follows_direct_bases_without_program_sources() {
    let base = "base/tsconfig.json";
    let middle = "other/tsconfig.build.json";
    let app = "app/tsconfig.json";
    assert_eq!(
        config_graph("dependents", base, "2")["files"],
        serde_json::json!([
            {"path": middle, "depth": 1, "via": ["asset"]},
            {"path": app, "depth": 2, "via": ["asset"]}
        ])
    );
    assert_eq!(
        config_graph("dependencies", app, "1")["files"],
        serde_json::json!([
            {"path": middle, "depth": 1, "via": ["asset"]},
            {"path": "packages/shared/strict.json", "depth": 1, "via": ["asset"]}
        ])
    );
}

#[test]
fn config_graph_reports_missing_base() {
    let report = config_graph("dependencies", "missing/tsconfig.json", "1");
    assert_eq!(report["files"], serde_json::json!([]));
    let diagnostics = report["diagnostics"].as_array().unwrap();
    assert_eq!(diagnostics.len(), 1, "{report}");
    assert_eq!(diagnostics[0]["kind"], "invalid-extends", "{report}");
    assert_eq!(
        diagnostics[0]["config"], "missing/tsconfig.json",
        "{report}"
    );
    assert!(
        diagnostics[0]["detail"]
            .as_str()
            .unwrap()
            .contains("./absent"),
        "{report}"
    );
}

#[test]
fn config_graph_deduplicates_catalog_owned_missing_base() {
    let report = config_graph_in(
        "load-tsconfig-extends-missing-target-errors",
        "dependencies",
        "tsconfig.json",
        "1",
    );
    assert_eq!(report["files"], serde_json::json!([]));
    let matching = report["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|d| d["config"] == "tsconfig.json" && d["kind"] == "invalid-extends")
        .count();
    assert_eq!(matching, 1, "{report}");
}

#[test]
fn config_graph_reports_invalid_config_missing_node_modules_and_workspace_fields() {
    let unreadable = config_graph_in(
        "config-links-gaps",
        "dependencies",
        "unreadable/tsconfig.build.json",
        "1",
    );
    assert_eq!(unreadable["files"], serde_json::json!([]));
    let diagnostics = unreadable["diagnostics"].as_array().unwrap();
    assert_eq!(diagnostics.len(), 1, "{unreadable}");
    assert_eq!(diagnostics[0]["kind"], "invalid-config", "{unreadable}");
    assert_eq!(
        diagnostics[0]["config"], "unreadable/tsconfig.build.json",
        "{unreadable}"
    );

    for (config, expected_detail) in [
        ("missing-nm/tsconfig.build.json", "missing-preset"),
        ("missing-nm-pkg/tsconfig.build.json", "empty-preset"),
    ] {
        let report = config_graph_in("config-links-gaps", "dependencies", config, "1");
        assert_eq!(report["files"], serde_json::json!([]));
        let diagnostics = report["diagnostics"].as_array().unwrap();
        assert_eq!(diagnostics.len(), 1, "{report}");
        assert_eq!(diagnostics[0]["kind"], "invalid-extends", "{report}");
        assert_eq!(diagnostics[0]["config"], config, "{report}");
        assert!(
            diagnostics[0]["detail"]
                .as_str()
                .unwrap()
                .contains(expected_detail),
            "{report}"
        );
    }

    let app = config_graph_in(
        "config-links-gaps",
        "dependencies",
        "app/tsconfig.build.json",
        "1",
    );
    assert_eq!(
        app["files"],
        serde_json::json!([
            {"path": "packages/exports-pkg/configs/base.json", "depth": 1, "via": ["asset"]},
            {"path": "packages/exports-pkg/configs/strict.json", "depth": 1, "via": ["asset"]},
            {"path": "packages/tsconfig-field/configs/preset.json", "depth": 1, "via": ["asset"]}
        ])
    );
    assert!(
        !app["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["config"] == "app/tsconfig.build.json"),
        "{app}"
    );
}

#[test]
fn config_graph_dependents_reports_config_gaps_for_configs_only() {
    let report = config_graph_in("config-links-gaps", "dependents", "base/tsconfig.json", "1");
    let pairs: Vec<(&str, &str)> = report["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| (d["kind"].as_str().unwrap(), d["config"].as_str().unwrap()))
        .collect();
    for expected in [
        ("invalid-config", "unreadable/tsconfig.build.json"),
        ("invalid-extends", "missing-base/tsconfig.build.json"),
        ("invalid-extends", "missing-nm/tsconfig.build.json"),
        ("invalid-extends", "missing-nm-pkg/tsconfig.build.json"),
    ] {
        assert!(
            pairs.contains(&expected),
            "missing {expected:?} in {report}"
        );
    }

    let source_report = config_graph_in("config-links-gaps", "dependents", "app/main.ts", "1");
    assert_eq!(source_report["diagnostics"], serde_json::json!([]));
}

fn config_graph_default_depth(fixture: &str, command: &str, path: &str) -> serde_json::Value {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../no-mistakes/fixtures/ts-resolver")
        .join(fixture);
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args([command, path, "--format", "json", "--lock-timeout", "0"])
        .arg("--root")
        .arg(root)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn config_graph_dependents_on_workspace_entry_skips_unrelated_config_gaps() {
    let fixture = "config-links-workspace-entry";
    let expected_files =
        serde_json::json!([{"path": "packages/app/package.json", "depth": 1, "via": ["package"]}]);
    for command in ["dependents", "related"] {
        let report = config_graph_default_depth(fixture, command, "packages/ui/src/index.ts");
        assert_eq!(report["files"], expected_files, "{command}: {report}");
        assert_eq!(
            report["diagnostics"],
            serde_json::json!([]),
            "{command}: {report}"
        );
    }

    let config_report = config_graph_default_depth(fixture, "dependents", "base/tsconfig.json");
    let config_diagnostics = config_report["diagnostics"].as_array().unwrap();
    assert!(
        config_diagnostics
            .iter()
            .any(|d| d["kind"] == "invalid-extends"
                && d["config"] == "missing-base/tsconfig.build.json"),
        "{config_report}"
    );

    let app_deps = config_graph_default_depth(fixture, "dependencies", "packages/app/package.json");
    assert!(
        app_deps["files"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["path"] == "packages/ui/src/index.ts"),
        "{app_deps}"
    );
    assert_eq!(app_deps["diagnostics"], serde_json::json!([]), "{app_deps}");

    let missing_deps =
        config_graph_default_depth(fixture, "dependencies", "missing-base/tsconfig.build.json");
    let missing_diagnostics = missing_deps["diagnostics"].as_array().unwrap();
    assert!(
        missing_diagnostics
            .iter()
            .any(|d| d["kind"] == "invalid-extends"
                && d["config"] == "missing-base/tsconfig.build.json"),
        "{missing_deps}"
    );
}

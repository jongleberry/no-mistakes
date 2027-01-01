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

fn config_graph(command: &str, path: &str, depth: &str) -> serde_json::Value {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../no-mistakes/fixtures/ts-resolver/config-links");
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
    assert!(
        report["diagnostics"].to_string().contains("./absent"),
        "{report}"
    );
}

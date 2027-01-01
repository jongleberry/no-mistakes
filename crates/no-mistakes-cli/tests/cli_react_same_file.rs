//! `react check --assert-no-fetch` follows the components that a page renders
//! and that no export names.

use std::path::PathBuf;
use std::process::Command;

#[test]
fn named_barrel_and_helper_fetches() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/react-traits-components/fetch-indirection/fixture");
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["react", "check", "--root"])
        .arg(root)
        .args([
            "--assert-no-fetch",
            "src/View.tsx",
            "src/index.ts",
            "--json",
        ])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let rows: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    insta::assert_snapshot!(serde_json::to_string_pretty(&rows).unwrap());
}

/// The exit code, the findings (`[]` when there are none) and stderr.
fn check(page: &str) -> (Option<i32>, serde_json::Value, String) {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/nextjs-fetches/react-same-file-child/fixture"),
    );
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["react", "check", &format!("app/{page}/page.tsx"), "--root"])
        .arg(root)
        .args(["--assert-no-fetch", "--json"])
        .output()
        .unwrap();
    (
        output.status.code(),
        serde_json::from_slice(&output.stdout).unwrap_or_default(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

#[test]
fn a_fetch_behind_a_child_that_is_not_exported_is_found() {
    for page in [
        "alias",
        "chain",
        "collision",
        "dynamic",
        "element",
        "helper",
        "lazy",
        "template-dynamic",
        "template-lazy",
        "wrapped",
    ] {
        let (code, findings, stderr) = check(page);
        assert_eq!(code, Some(1), "{page}: {stderr}");
        let components: Vec<_> = findings
            .as_array()
            .unwrap()
            .iter()
            .map(|finding| finding["component"].as_str().unwrap())
            .collect();
        assert_eq!(components, ["default"], "{page}");
    }
}

#[test]
fn a_component_that_renders_the_named_default_export_is_found() {
    let (code, findings, _) = check("default-name");
    assert_eq!(code, Some(1));
    assert_eq!(findings[1]["component"], "Preview");
}

#[test]
fn an_unused_component_and_a_rebound_name_are_not_followed() {
    let (code, findings, stderr) = check("clean");
    assert_eq!(code, Some(0), "{stderr}");
    assert_eq!(findings, serde_json::json!([]));
}

#[test]
fn an_unread_file_below_a_child_that_is_not_exported_is_named() {
    let (code, _, stderr) = check("unread");
    assert_eq!(code, Some(2), "{stderr}");
    assert!(stderr.contains("warning: ui/Broken.tsx:2:22: "), "{stderr}");
}

#[test]
fn default_exported_helper_function_is_followed_and_generator_is_not() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/react-traits-components/default-helper-fetch/fixture");
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args([
            "react",
            "check",
            "src/Ledger.tsx",
            "src/LazyLedger.tsx",
            "--root",
        ])
        .arg(root)
        .args(["--assert-no-fetch", "--json"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let rows: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let pairs: Vec<_> = rows
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            (
                r["file"].as_str().unwrap(),
                r["component"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        pairs,
        [
            ("src/LazyLedger.tsx", "default"),
            ("src/Ledger.tsx", "default"),
            ("src/Ledger.tsx", "LedgerPanel"),
        ]
    );
}

#[test]
fn usages_outside_root_reports_exported_prop_types() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/react-traits-usages/outside-prepared-props/fixture/app");
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["react", "usages", "../shared/Badge.tsx#Badge", "--root"])
        .arg(root)
        .args(["--format", "json"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        report["propTypes"],
        serde_json::json!(["BadgeProps", "BadgeTone"])
    );
    assert!(report.get("incompleteFiles").is_none());
}

#[test]
fn render_fetch_timing() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/react-traits-components/render-fetch/fixture");
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .arg("react")
            .args(args)
            .arg("--root")
            .arg(&root)
            .args(["--format", "json"])
            .output()
            .unwrap()
    };
    let output = run(&["analyze", "Timing.tsx"]);
    assert!(output.status.success());
    let rows: Vec<serde_json::Value> = serde_json::from_slice(&output.stdout).unwrap();
    assert!(
        rows.iter()
            .all(|row| row.get("inheritedFromChildren").is_none()),
        "{rows:?}"
    );
    let shapes: Vec<_> = rows
        .iter()
        .flat_map(|row| row["fetches"].as_array().unwrap())
        .map(|f| f["shape"].as_str().unwrap())
        .collect();
    assert_eq!(
        shapes,
        [
            "GET /map",
            "GET /memo",
            "GET /state",
            "GET /run",
            "GET /body",
            "GET /local",
            "GET /called",
            "GET /iife",
            "GET /filter",
            "GET /each"
        ]
    );
    let usages = run(&["usages", "Timing.tsx#Eager"]);
    let report: serde_json::Value = serde_json::from_slice(&usages.stdout).unwrap();
    assert_eq!(report["target"]["fetches"], rows.last().unwrap()["fetches"]);
    let limited = run(&[
        "usages",
        "Unknown.tsx#Unknown",
        "--scan",
        "Timing.tsx",
        "--include",
        "tests",
    ]);
    let limited: serde_json::Value = serde_json::from_slice(&limited.stdout).unwrap();
    assert!(limited["target"].get("fetches").is_none());
    assert!(limited.get("incompleteFiles").is_none());
    let uncertain = run(&["usages", "Unknown.tsx#Unknown"]);
    let report: serde_json::Value = serde_json::from_slice(&uncertain.stdout).unwrap();
    assert_eq!(report["incompleteFiles"][0]["reason"], "missing-facts");
    assert_eq!(report["target"]["fetches"], serde_json::json!([]));
    let unknown = run(&["check", "--assert-no-fetch", "Unknown.tsx"]);
    assert_eq!(unknown.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&unknown.stderr).contains("Unknown"));
}

#[test]
fn render_fetch_value_uses() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/react-traits-components/render-fetch/fixture");
    for (file, shape) in [
        ("Class.tsx", Some("GET /class")),
        ("Object.tsx", Some("GET /object")),
        ("Promise.tsx", Some("GET /executor")),
        ("Assignment.tsx", Some("GET /assigned")),
        ("Choice.tsx", None),
        ("Prop.tsx", None),
        ("Children.tsx", None),
        ("Options.tsx", None),
        ("Rebound.tsx", None),
        ("UnknownMethod.tsx", None),
        ("CustomEvent.tsx", None),
        ("Adapter.tsx", None),
        ("AdapterFind.tsx", None),
        ("StoredChoice.tsx", None),
        ("Element.tsx", None),
        ("Unresolved.tsx", None),
        ("UnknownThen.tsx", None),
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args(["react", "analyze", file, "--format", "json", "--root"])
            .arg(&root)
            .output()
            .unwrap();
        let rows: Vec<serde_json::Value> = serde_json::from_slice(&output.stdout).unwrap();
        let row = &rows[0];
        let fetches = row["fetches"].as_array().unwrap();
        if let Some(expected) = shape {
            assert_eq!(fetches.len(), 1, "{file}: {row}");
            assert_eq!(fetches[0]["shape"], expected, "{file}");
            assert!(row.get("inheritedFromChildren").is_none(), "{file}: {row}");
        } else {
            assert!(fetches.is_empty(), "{file}: {row}");
            assert_eq!(
                row["inheritedFromChildren"]["incompleteFiles"][0]["reason"], "missing-facts",
                "{file}: {row}"
            );
        }
    }
}

#[test]
fn render_fetch_helper_bindings() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/react-traits-components/render-fetch/fixture");
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args([
            "react",
            "analyze",
            "Helpers.tsx",
            "--format",
            "json",
            "--root",
        ])
        .arg(root)
        .output()
        .unwrap();
    let rows: Vec<serde_json::Value> = serde_json::from_slice(&output.stdout).unwrap();
    assert!(rows[0].get("inheritedFromChildren").is_none(), "{rows:?}");
    let shapes: Vec<_> = rows[0]["fetches"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["shape"].as_str().unwrap())
        .collect();
    assert_eq!(
        shapes,
        ["GET /default", "GET /captured", "GET /outer", "GET /result"]
    );
}

#[test]
fn render_fetch_hook_dependencies_and_dom_callbacks() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/react-traits-components/render-fetch/fixture");
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args([
            "react",
            "analyze",
            "Hooks.tsx",
            "--format",
            "json",
            "--root",
        ])
        .arg(root)
        .output()
        .unwrap();
    let rows: Vec<serde_json::Value> = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(rows.len(), 7);
    for row in rows {
        let name = row["name"].as_str().unwrap();
        let shapes: Vec<_> = row["fetches"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["shape"].as_str().unwrap())
            .collect();
        if name == "AlsoCalled" {
            assert_eq!(shapes, ["GET /called", "GET /evaluated"]);
        } else {
            assert!(shapes.is_empty(), "{row}");
        }
        let incomplete = row["inheritedFromChildren"]["incompleteFiles"].is_array();
        assert_eq!(
            incomplete,
            name.starts_with("Custom") || name == "OtherArray",
            "{row}"
        );
    }
}

#[test]
fn render_fetch_invocations() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/react-traits-components/render-fetch/fixture");
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args([
            "react",
            "analyze",
            "Invocations.tsx",
            "--format",
            "json",
            "--root",
        ])
        .arg(root)
        .output()
        .unwrap();
    let rows: Vec<serde_json::Value> = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(rows.len(), 9, "{rows:?}");
    for row in rows {
        let expected = match row["name"].as_str().unwrap() {
            "Nested" => vec!["GET /arrow", "GET /function", "GET /member"],
            "Factories" => vec!["GET /direct", "GET /stored", "GET /object"],
            "Mounted" => vec!["GET /constructor"],
            _ => vec!["GET /module"],
        };
        let shapes: Vec<_> = row["fetches"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["shape"].as_str().unwrap())
            .collect();
        assert_eq!(shapes, expected, "{row}");
        assert!(row.get("inheritedFromChildren").is_none(), "{row}");
    }
}

#[test]
fn render_fetch_hook_values() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/react-traits-components/render-fetch/fixture");
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args([
            "react",
            "analyze",
            "HookValues.tsx",
            "--format",
            "json",
            "--root",
        ])
        .arg(root)
        .output()
        .unwrap();
    let rows: Vec<serde_json::Value> = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(rows.len(), 11);
    for row in rows {
        let name = row["name"].as_str().unwrap();
        let expected = match name {
            "MemoElement" | "MemoCall" => vec!["GET /memo"],
            "RefElement" | "RefCall" => vec!["GET /ref"],
            "StateElement" | "StateCall" => vec!["GET /state"],
            "MemoLater" | "RefLater" | "StateLater" | "MemoChoice" | "StateChoice" => vec![],
            _ => panic!("unexpected component {name}"),
        };
        let shapes: Vec<_> = row["fetches"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["shape"].as_str().unwrap())
            .collect();
        assert_eq!(shapes, expected, "{row}");
        assert_eq!(
            row["inheritedFromChildren"]["incompleteFiles"][0]["reason"].as_str(),
            name.ends_with("Choice").then_some("missing-facts"),
            "{row}"
        );
    }
}

#[test]
fn selected_render_fetches() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/react-traits-usages/selected-fetch/fixture");
    for (target, expected) in [
        ("Components.tsx#Button", Some("GET /button")),
        ("Components.tsx#Icon", Some("GET /icon")),
        ("Components.tsx#default", Some("GET /panel")),
        ("Components.tsx#Factory", None),
        ("barrel.ts#Button", Some("GET /button")),
        ("barrel.ts#Action", Some("GET /button")),
        ("barrel.ts#default", Some("GET /panel")),
        ("index.ts#Action", Some("GET /button")),
        ("index.ts#Panel", Some("GET /panel")),
        ("barrel.ts#Missing", None),
        ("barrel.ts#Typo", None),
        ("external.ts#Public", Some("GET /remote")),
        ("conflict.ts#Button", None),
        ("conflict.ts#Cycle", None),
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args(["react", "usages", target, "--format", "json", "--root"])
            .arg(&root)
            .output()
            .unwrap();
        let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        if expected.is_none() && target != "Components.tsx#Factory" {
            let warning = String::from_utf8_lossy(&output.stderr);
            assert!(warning.contains("Cannot resolve the declaring file for"));
            assert!(!warning.contains("could not be read"));
            assert_eq!(
                report["incompleteFiles"][0]["file"],
                report["target"]["file"]
            );
            assert_eq!(report["incompleteFiles"][0]["reason"], "missing-facts");
            assert!(report["target"].get("fetches").is_none());
            continue;
        }
        assert!(output.status.success(), "{target}: {report}");
        assert!(
            report.get("incompleteFiles").is_none(),
            "{target}: {report}"
        );
        let shapes: Vec<_> = report["target"]["fetches"]
            .as_array()
            .unwrap()
            .iter()
            .map(|request| request["shape"].as_str().unwrap())
            .collect();
        assert_eq!(shapes, expected.into_iter().collect::<Vec<_>>(), "{target}");
    }
}

#[test]
fn wrapped_class_render_roots() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/react-traits-usages/selected-fetch/fixture");
    for file in ["Constructor.tsx", "Mount.tsx"] {
        let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args(["react", "analyze", file, "--json", "--root"])
            .arg(&root)
            .output()
            .unwrap();
        let rows: Vec<serde_json::Value> = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(rows.len(), 5, "{file}: {rows:?}");
        for row in rows {
            let expected = match row["name"].as_str().unwrap() {
                "default" => Some("GET /default"),
                "Named" => Some("GET /named"),
                "Nested" => Some("GET /nested"),
                "Parent" => {
                    assert_eq!(row["inheritedFromChildren"]["hasFetch"], true, "{row}");
                    None
                }
                "Factory" => None,
                _ => panic!("unexpected component {row}"),
            };
            let fetches = row["fetches"].as_array().unwrap();
            assert_eq!(fetches.len(), usize::from(expected.is_some()), "{row}");
            assert_eq!(
                fetches.first().map(|f| f["shape"].as_str().unwrap()),
                expected,
                "{row}"
            );
            assert!(
                row["inheritedFromChildren"]["incompleteFiles"].is_null(),
                "{row}"
            );
        }
    }
}

use super::check_json_snapshot::{assert_saved_fixture, rules_path};

#[test]
fn cross_module_check_json_snapshot() {
    let root = rules_path("cross-module", "fixture", "");
    let cases = [
        "definite",
        "default",
        "advise",
        "report",
        "ignore",
        "custom",
        "edges",
        "diamond",
        "factories",
        "opaque-factories",
        "mixed",
        "scoped-symbols",
    ]
    .map(|policy| {
        (
            policy,
            root.clone(),
            rules_path("cross-module", "configs", &format!("{policy}.yml")),
        )
    });
    assert_saved_fixture("cross_module", &cases);
}

#[test]
fn cross_module_diamonds_analyze_shared_bindings_once() {
    let root = rules_path("cross-module", "fixture", "");
    let config = rules_path("cross-module", "configs", "diamond.yml");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(root)
        .arg("--config")
        .arg(config)
        .args([
            "--jobs",
            "1",
            "--lock-timeout",
            "0",
            "--verbose-timings",
            "--json",
        ])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    // The export count includes both imported JSX components.
    for count in [
        "export_resolutions: 15",
        "component_resolutions: 8",
        "object_resolutions: 5",
    ] {
        let expected = format!("[work] cross_module.{count}");
        assert!(stderr.lines().any(|line| line == expected), "{stderr}");
    }
}

#[test]
fn cross_module_type_reexports_keep_their_own_load_kind_target() {
    let root = rules_path("cross-module", "fixture", "");
    let config = rules_path("cross-module", "configs", "dual.yml");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args([
            "check",
            "--root",
            root.to_str().unwrap(),
            "--config",
            config.to_str().unwrap(),
            "--format",
            "json",
            "--lock-timeout",
            "0",
        ])
        .output()
        .expect("no-mistakes should run");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).expect("utf8 stdout");
    let report: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    for category in ["rules", "advisories", "warnings"] {
        assert!(
            report[category]
                .as_array()
                .unwrap()
                .iter()
                .all(|item| { item["file"].as_str() != Some("type-dual-entry.ts") }),
            "{category}: {report:#}"
        );
    }
}

#[test]
fn imported_component_factories_check_json_snapshot() {
    let root = rules_path("cross-module", "imported", "");
    let config = rules_path("cross-module", "configs", "imported.yml");
    assert_saved_fixture(
        "imported_component_factories",
        &[("imported", root, config)],
    );
}

#[test]
fn component_spread_sources_check_json_snapshot() {
    let root = rules_path("cross-module", "spreads", "");
    let config = root.join("cases.yml");
    assert_saved_fixture("component_spread_sources", &[("sources", root, config)]);
}

#[test]
fn jsx_proof_cases() {
    let root = rules_path("cross-module", "jsx-proofs", "");
    let cases =
        ["example", "uncertain"].map(|case| (case, root.join(case), root.join("rules.yml")));
    assert_saved_fixture("jsx_proof_cases", &cases);
}

#[test]
fn jsx_caller_proofs() {
    let root = rules_path("cross-module", "jsx-proofs", "");
    let cases = [
        "simple",
        "missing",
        "open-callers",
        "values",
        "type-exports",
    ]
    .map(|case| (case, root.join(case), root.join("rules.yml")));
    let reports = super::check_json_snapshot::assert_saved_fixture_report(
        "jsx_caller_proofs",
        &cases,
        &[],
        &["--timeout", "0"],
    );
    assert_eq!(
        reports["simple"]["report"]["advisories"],
        serde_json::json!([])
    );
    assert_eq!(
        reports["open-callers"]["report"]["rules"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let type_export_files: std::collections::BTreeSet<_> = reports["type-exports"]["report"]
        ["advisories"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|item| item["file"].as_str())
        .collect();
    for entry in [
        "entry-export-type.tsx",
        "entry-rename-type.tsx",
        "entry-namespace-type.tsx",
    ] {
        assert!(
            type_export_files.contains(entry),
            "expected advisory for {entry}, got {type_export_files:?}"
        );
    }
}

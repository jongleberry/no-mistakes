use super::check_json_snapshot::{assert_saved_fixture, rules_path};

#[test]
fn cross_module_check_json_snapshot() {
    let root = rules_path("cross-module", "fixture", "");
    let cases = [
        "definite", "default", "advise", "report", "ignore", "custom", "edges", "diamond",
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
    // The export count includes the import of the diamond's JSX component.
    for count in ["export_resolutions: 7", "component_resolutions: 4"] {
        let expected = format!("[work] cross_module.{count}");
        assert!(stderr.lines().any(|line| line == expected), "{stderr}");
    }
}

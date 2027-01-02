// no-mistakes-disable-file test-correspondence: CLI subprocess exercises the compiled binary
use super::{cargo_workspace_fixture, plan_cargo_in};
use std::path::PathBuf;

fn fixture(name: &str) -> PathBuf {
    cargo_workspace_fixture()
        .parent()
        .unwrap()
        .with_file_name(name)
}

#[test]
fn dispatch_keeps_features_for_the_whole_test_target() {
    let root = cargo_workspace_fixture().with_file_name("dispatch-features");
    let file = "app/tests/suite/render.rs";
    let plan = plan_cargo_in(&root, &["--changed-file", file]);
    let selected = plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .find(|test| test["test_file"] == file)
        .unwrap();
    assert_eq!(
        selected["targets"][0]["runner_args"],
        serde_json::json!([
            "--manifest-path",
            "app/Cargo.toml",
            "-p",
            "app",
            "--features",
            "extra",
            "--test",
            "suite"
        ]),
        "{plan:#}"
    );
}

#[test]
fn workspace_features_follow_the_resolver() {
    for (workspace, file, expected) in [
        (
            "cargo-unified",
            "kit/tests/serde.rs",
            "--features base,serde --test serde",
        ),
        (
            "cargo-unified",
            "kit/tests/dev.rs",
            "--features dev --test dev",
        ),
        (
            "cargo-unified",
            "kit/src/gated.rs",
            "--features serde --lib -- gated::",
        ),
        (
            "cargo-unified",
            "kit/tests/forwarded.rs",
            "--features forwarded --test forwarded",
        ),
        (
            "cargo-unified",
            "kit/src/alternative.rs",
            "--lib -- choice::",
        ),
        (
            "cargo-unified",
            "kit/src/inline.rs",
            "--features dev --lib -- inline::",
        ),
        ("cargo-unified", "kit/tests/basic.rs", "--test basic"),
        (
            "cargo-resolver-one",
            "kit/tests/combined.rs",
            "--features host,other --test combined",
        ),
    ] {
        let plan = plan_cargo_in(&fixture(workspace), &["--changed-file", file]);
        let targets = plan["execution_targets"].as_array().unwrap();
        assert_eq!(targets.len(), 1, "{plan:#}");
        let args = targets[0]["runner_args"].as_array().unwrap();
        let package = if workspace == "cargo-unified" {
            "core-kit"
        } else {
            "kit"
        };
        assert_eq!(
            args.iter()
                .map(|v| v.as_str().unwrap())
                .collect::<Vec<_>>()
                .join(" "),
            format!("--manifest-path kit/Cargo.toml -p {package} {expected}")
        );
    }
}

#[test]
fn disabled_features_explain_the_omission() {
    for (file, feature) in [
        ("kit/tests/build.rs", "build"),
        ("kit/tests/unused.rs", "unused"),
        ("kit/tests/unused/helper.rs", "unused"),
        ("kit/src/disabled.rs", "unused"),
        ("kit/src/dormant.rs", "unused"),
    ] {
        let plan = plan_cargo_in(&fixture("cargo-unified"), &["--changed-file", file]);
        assert_eq!(plan["selected_tests"], serde_json::json!([]), "{plan:#}");
        let warning = &plan["warnings"][0];
        assert_eq!(warning["type"], "cargo-target-unresolved");
        assert_eq!(warning["file"], file);
        assert!(warning["message"]
            .as_str()
            .unwrap()
            .contains(&format!("`{feature}`")));
    }
}

#[test]
fn workspace_gate_self_target() {
    assert_command("kit/tests/own.rs", "--features own --test own");
}

#[test]
fn workspace_gate_self_module() {
    assert_command(
        "kit/src/self_check.rs",
        "--features own --lib -- self_check::",
    );
}

#[test]
fn workspace_gate_inline_twins() {
    assert_command("kit/tests/twins.rs", "--test twins");
}

#[test]
fn workspace_gate_external_twin() {
    let file = "kit/src/mixed.rs";
    let plan = plan_cargo_in(&fixture("cargo-unified"), &["--changed-file", file]);
    let selected = plan["selected_tests"].as_array().unwrap();
    assert!(
        selected.iter().any(|test| {
            test["test_file"] == file
                && test["reasons"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|reason| reason["via"] == serde_json::json!(["self"]))
        }),
        "{plan:#}"
    );
}

#[test]
fn workspace_gate_whole_target() {
    assert_command("kit/tests/whole.rs", "--features dev --test whole");
}

fn assert_command(file: &str, expected: &str) {
    let plan = plan_cargo_in(&fixture("cargo-unified"), &["--changed-file", file]);
    let targets = plan["execution_targets"].as_array().unwrap();
    assert_eq!(targets.len(), 1, "{plan:#}");
    let args = targets[0]["runner_args"].as_array().unwrap();
    assert_eq!(
        args.iter()
            .map(|v| v.as_str().unwrap())
            .collect::<Vec<_>>()
            .join(" "),
        format!("--manifest-path kit/Cargo.toml -p core-kit {expected}")
    );
}

#[test]
fn workspace_gate_proc_macro() {
    assert_command("kit/tests/host.rs", "--features macro-only --test host");
}

#[test]
fn workspace_gate_proc_macro_dev() {
    assert_command(
        "kit/tests/macro_dev.rs",
        "--features macro-dev --test macro_dev",
    );
}

#[test]
fn workspace_gate_proc_macro_self_dev() {
    let plan = plan_cargo_in(
        &fixture("cargo-unified"),
        &["--changed-file", "derive/src/member.rs"],
    );
    let target = plan["execution_targets"]
        .as_array()
        .unwrap()
        .iter()
        .find(|target| target["project"] == "derive")
        .unwrap();
    assert_eq!(
        target["runner_args"],
        serde_json::json!([
            "--manifest-path",
            "derive/Cargo.toml",
            "-p",
            "derive",
            "--features",
            "self-test",
            "--lib"
        ]),
        "{plan:#}"
    );
}

#[test]
fn workspace_gate_proc_macro_outside_workspace() {
    let plan = plan_cargo_in(
        &fixture("cargo-unified"),
        &["--changed-file", "kit/tests/external.rs"],
    );
    assert_eq!(plan["selected_tests"], serde_json::json!([]), "{plan:#}");
    assert!(plan["warnings"][0]["message"]
        .as_str()
        .unwrap()
        .contains("`external-only`"));
}

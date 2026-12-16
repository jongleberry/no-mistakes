// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use super::{cargo_workspace_fixture, plan_cargo_in};

#[test]
fn disabled_reader_scope() {
    let root = cargo_workspace_fixture().with_file_name("excluded-disabled-reader");
    for (environment, file) in [
        ("ci", "disabled"),
        ("full", "disabled"),
        ("ci", "mixed"),
        ("child", "disabled"),
    ] {
        let plan = plan_cargo_in(
            &root,
            &[
                "--environment",
                environment,
                "--changed-file",
                &format!("shared/tests/{file}.rs"),
            ],
        );
        insta::assert_snapshot!(
            format!("{file}_reader_{environment}"),
            serde_json::to_string_pretty(&plan).unwrap()
        );
    }
}

#[test]
fn disabled_reader_scope_keeps_opaque_inputs() {
    let root = cargo_workspace_fixture().with_file_name("opaque-disabled-reader");
    let plan = plan_cargo_in(
        &root,
        &[
            "--environment",
            "ci",
            "--changed-file",
            "shared/tests/disabled.rs",
        ],
    );
    assert_eq!(plan["fallback_triggered"], true);
    insta::assert_snapshot!(
        "opaque_disabled_reader",
        serde_json::to_string_pretty(&plan).unwrap()
    );
}

#[test]
fn cargo_view_reuse_preserves_fallback_and_disabled_target_diagnostics() {
    let root = cargo_workspace_fixture().with_file_name("view-reuse");
    for (case, file) in [
        ("input", "a/input.txt"),
        ("disabled", "a/tests/disabled.rs"),
    ] {
        let plan = plan_cargo_in(&root, &["--environment", "ci", "--changed-file", file]);
        insta::assert_snapshot!(
            format!("view_{case}"),
            serde_json::to_string_pretty(&plan).unwrap()
        );
    }
}

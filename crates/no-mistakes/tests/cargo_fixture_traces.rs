// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use super::{includes_fixture, plan_cargo, plan_cargo_in, selected_files};
use std::path::PathBuf;

fn computed_include_cross_package_fixture() -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/test-plan/cargo-workspace-plan/computed-include-cross-package"),
    )
}

fn computed_include_rustmod_owner_fixture() -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/test-plan/cargo-workspace-plan/computed-include-rustmod-owner"),
    )
}

fn computed_include_targetless_reader_fixture() -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/test-plan/cargo-workspace-plan/computed-include-targetless-reader"),
    )
}

#[test]
fn directly_selected_readers_preserve_exact_fixture_evidence() {
    let plan = plan_cargo_in(
        &includes_fixture(),
        &[
            "--changed-file",
            "fixtures/cat/case/data.txt",
            "--changed-file",
            "src/helpers_host.rs",
            "--changed-file",
            "tests/file_reader.rs",
            "--changed-file",
            "tests/portable_reader.rs",
            "--changed-file",
            "tests/root_reader.rs",
        ],
    );
    assert_eq!(plan["fallback_triggered"], false, "{plan:#}");
    assert_eq!(
        selected_files(&plan),
        [
            "src/helpers_host.rs",
            "tests/computed_reader.rs",
            "tests/file_reader.rs",
            "tests/portable_reader.rs",
            "tests/root_reader.rs",
        ]
    );
}

#[test]
fn confirmed_helper_path_accounts_for_fixture_despite_possible_short_read() {
    let plan = plan_cargo_in(
        &computed_include_cross_package_fixture(),
        &["--changed-file", "fixtures/data.txt"],
    );
    assert_eq!(plan["fallback_triggered"], true, "{plan:#}");
    assert_eq!(selected_files(&plan), ["caller/tests/possible.rs"]);
    let reason = plan["fallback_reason"].as_str().unwrap();
    assert!(reason.contains("has an unresolved fixture read at line"), "{plan:#}");
    assert!(!reason.contains("matched no static Cargo test reference"), "{plan:#}");
}

#[test]
fn rustmod_only_exact_reader_does_not_suppress_owner_fallback() {
    let plan = plan_cargo_in(
        &computed_include_rustmod_owner_fixture(),
        &["--changed-file", "fixtures/data.txt"],
    );
    assert_eq!(plan["fallback_triggered"], true, "{plan:#}");
    assert_eq!(
        selected_files(&plan),
        ["caller/tests/possible.rs", "src/lib.rs"]
    );
    let reason = plan["fallback_reason"].as_str().unwrap();
    assert!(reason.contains("has an unresolved fixture read at line"), "{plan:#}");
    assert!(
        reason.contains("fixture `fixtures/data.txt` matched no static Cargo test reference"),
        "{plan:#}"
    );
}

#[test]
fn targetless_exact_reader_does_not_suppress_owner_fallback() {
    let plan = plan_cargo_in(
        &computed_include_targetless_reader_fixture(),
        &["--changed-file", "fixtures/possible-only.txt"],
    );
    assert_eq!(plan["fallback_triggered"], true, "{plan:#}");
    assert_eq!(
        selected_files(&plan),
        [
            "caller/tests/possible.rs",
            "caller/tests/support/reference.rs",
            "tests/unrelated.rs",
        ]
    );
    let reason = plan["fallback_reason"].as_str().unwrap();
    assert!(reason.contains("has an unresolved fixture read at line"), "{plan:#}");
    assert!(
        reason.contains(
            "fixture `fixtures/possible-only.txt` matched no static Cargo test reference"
        ),
        "{plan:#}"
    );
}

#[test]
fn uncertain_computed_read_keeps_reader_and_owner_fallbacks() {
    let plan = plan_cargo_in(
        &computed_include_cross_package_fixture(),
        &["--changed-file", "fixtures/possible-only.txt"],
    );
    assert_eq!(plan["fallback_triggered"], true, "{plan:#}");
    assert_eq!(
        selected_files(&plan),
        ["caller/tests/possible.rs", "tests/unrelated.rs"]
    );
    let reason = plan["fallback_reason"].as_str().unwrap();
    assert!(reason.contains("has an unresolved fixture read at line"), "{plan:#}");
    assert!(
        reason.contains(
            "fixture `fixtures/possible-only.txt` matched no static Cargo test reference"
        ),
        "{plan:#}"
    );
}

#[test]
fn cargo_fixture_without_any_reader_keeps_owner_fallback() {
    let plan = plan_cargo_in(
        &computed_include_cross_package_fixture(),
        &["--changed-file", "fixtures/orphan.txt"],
    );
    assert_eq!(plan["fallback_triggered"], true, "{plan:#}");
    assert_eq!(
        selected_files(&plan),
        ["caller/tests/possible.rs", "tests/unrelated.rs"]
    );
    let reason = plan["fallback_reason"].as_str().unwrap();
    assert!(
        reason.contains(
            "fixture `fixtures/orphan.txt` matched no static Cargo test reference"
        ),
        "{plan:#}"
    );
}

#[test]
fn directly_selected_computed_reader_still_needs_fallback() {
    for fixture in [
        "crates/app/fixtures/unmatched/orphan.txt",
        "crates/app/fixtures/unmatched/computed.txt",
    ] {
        let plan = plan_cargo(&[
            "--changed-file",
            fixture,
            "--changed-file",
            "crates/app/tests/sub_fixture.rs",
        ]);
        assert_eq!(plan["fallback_triggered"], true, "{plan:#}");
        assert!(selected_files(&plan).contains(&"crates/app/tests/sub_a.rs"));
    }
}

#[test]
fn fixture_edits_select_helper_file_and_root_readers_without_fallback() {
    let root = includes_fixture();
    for changed in [
        "fixtures/cat/case/data.txt",
        "test-cases/codebase-analysis/demo/fixture/data.txt",
    ] {
        let plan = plan_cargo_in(&root, &["--changed-file", changed]);
        assert_eq!(plan["fallback_triggered"], false, "for {changed}: {plan:#}");
        let mut expected = vec![
            "src/helpers_host.rs",
            "tests/file_reader.rs",
            "tests/portable_reader.rs",
            "tests/root_reader.rs",
        ];
        if changed.starts_with("fixtures/") {
            expected.insert(1, "tests/computed_reader.rs");
        }
        assert_eq!(selected_files(&plan), expected);
    }
}

#[test]
fn all_direct_readers_still_account_for_the_fixture_in_ci() {
    let plan = plan_cargo_in(
        &includes_fixture(),
        &[
            "--changed-file",
            "fixtures/cat/case/data.txt",
            "--changed-file",
            "src/helpers_host.rs",
            "--changed-file",
            "tests/file_reader.rs",
            "--changed-file",
            "tests/portable_reader.rs",
            "--changed-file",
            "tests/root_reader.rs",
            "--changed-file",
            "tests/computed_reader.rs",
        ],
    );
    assert_eq!(plan["fallback_triggered"], false, "{plan:#}");
    assert!(plan.get("unaccounted_changed_files").is_none(), "{plan:#}");
    let reader = plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .find(|test| test["test_file"] == "tests/file_reader.rs")
        .unwrap();
    assert!(
        reader["reasons"]
            .as_array()
            .unwrap()
            .iter()
            .any(
                |reason| reason["changed_file"] == "fixtures/cat/case/data.txt"
                    && reason["via"][0] == "resource"
            ),
        "{plan:#}"
    );
}

#[test]
fn fallback_slots_are_spent_only_on_new_tests() {
    let plan = plan_cargo(&[
        "--changed-file",
        "crates/app/tests/sub_a.rs",
        "--changed-file",
        "crates/app/fixtures/unmatched/orphan.txt",
        "--limit-files",
        "2",
    ]);
    assert_eq!(plan["fallback_triggered"], true, "{plan:#}");
    assert_eq!(selected_files(&plan).len(), 2, "{plan:#}");
    assert!(selected_files(&plan).contains(&"crates/app/tests/sub_a.rs"));
}

#[test]
fn workspace_config_opt_out_retains_package_fallback() {
    let plan = plan_cargo(&[
        "--changed-file",
        "Cargo.toml",
        "--global-config-fallback=false",
    ]);
    assert_eq!(plan["fallback_triggered"], false, "{plan:#}");
    assert!(selected_files(&plan).is_empty(), "{plan:#}");
    let app = plan_cargo(&[
        "--changed-file",
        "Cargo.toml",
        "--changed-file",
        "crates/app/Cargo.toml",
        "--global-config-fallback=false",
    ]);
    assert_eq!(app["fallback_triggered"], true, "{app:#}");
    assert!(selected_files(&app).contains(&"crates/app/tests/sub_a.rs"));
    assert!(!selected_files(&app).contains(&"crates/core/src/alpha.rs"));
}

#[test]
fn workspace_opt_out_still_schedules_the_root_package() {
    let root = super::cargo_workspace_fixture().with_file_name("constructors");
    let plan = plan_cargo_in(
        &root,
        &[
            "--changed-file",
            "Cargo.toml",
            "--global-config-fallback=false",
        ],
    );
    assert_eq!(plan["fallback_triggered"], true, "{plan:#}");
    assert_eq!(
        selected_files(&plan),
        ["tests/computed.rs", "tests/literal.rs", "tests/plain.rs"]
    );
}

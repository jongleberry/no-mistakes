// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use super::{cargo_workspace_fixture, plan_cargo_in, selected_files};

fn fixture(name: &str) -> std::path::PathBuf {
    cargo_workspace_fixture().with_file_name(name)
}

#[test]
fn literal_include_fragments_avoid_parse_failure_fallback_and_keep_consumers() {
    let root = fixture("literal-include-fragments");

    let unrelated = plan_cargo_in(&root, &["--changed-file", "crates/other/src/lib.rs"]);
    assert_eq!(unrelated["fallback_triggered"], false, "{unrelated:#}");
    assert_eq!(
        selected_files(&unrelated),
        vec!["crates/other/tests/smoke.rs"],
        "{unrelated:#}"
    );

    let view = plan_cargo_in(
        &root,
        &["--changed-file", "crates/cases/tests/cases/view_cases.rs"],
    );
    assert_eq!(view["fallback_triggered"], false, "{view:#}");
    // Bidirectional include edges in `test_modules/fixtures.rs` also reach
    // `second_consumer.rs` through `suite.rs -> predicate_cases.rs`.
    assert_eq!(
        selected_files(&view),
        vec![
            "crates/cases/tests/second_consumer.rs",
            "crates/cases/tests/suite.rs",
        ],
        "{view:#}"
    );

    let predicate = plan_cargo_in(
        &root,
        &[
            "--changed-file",
            "crates/cases/tests/cases/predicate_cases.rs",
        ],
    );
    assert_eq!(predicate["fallback_triggered"], false, "{predicate:#}");
    assert_eq!(
        selected_files(&predicate),
        vec![
            "crates/cases/tests/second_consumer.rs",
            "crates/cases/tests/suite.rs",
        ],
        "{predicate:#}"
    );
}

#[test]
fn unproven_or_ambiguous_include_fragments_keep_parse_failure_fallback() {
    for name in [
        "literal-include-nested-read",
        "literal-include-macro",
        "literal-include-malformed",
        "literal-include-attr",
        "literal-include-also-module",
        "literal-include-ambiguous-use",
    ] {
        let root = fixture(name);
        let plan = plan_cargo_in(&root, &["--changed-file", "crates/other/src/lib.rs"]);
        assert_eq!(
            plan["fallback_triggered"], true,
            "expected fallback for {name}: {plan:#}"
        );
        let reason = plan["fallback_reason"].as_str().unwrap_or_default();
        assert!(
            reason.contains("could not be parsed statically"),
            "expected parse failure reason for {name}, got: {reason:?}"
        );
    }
    let shared = fixture("literal-include-shared-owner");
    let shared_plan = plan_cargo_in(&shared, &["--changed-file", "crates/other/src/lib.rs"]);
    assert_eq!(
        shared_plan["fallback_triggered"], true,
        "expected fallback for literal-include-shared-owner: {shared_plan:#}"
    );
    let shared_reason = shared_plan["fallback_reason"].as_str().unwrap_or_default();
    assert!(
        shared_reason.contains("has an include Cargo cannot resolve"),
        "expected unresolved include reason for literal-include-shared-owner, got: {shared_reason:?}"
    );
}

#[test]
fn parent_dynamic_fixture_read_keeps_fallback_without_fragment_parse_failure() {
    let root = fixture("literal-include-parent-read");
    let unrelated = plan_cargo_in(&root, &["--changed-file", "crates/other/src/lib.rs"]);
    assert_eq!(unrelated["fallback_triggered"], true, "{unrelated:#}");
    let reason = unrelated["fallback_reason"].as_str().unwrap_or_default();
    assert!(
        reason.contains("unresolved fixture read"),
        "expected unresolved fixture read reason, got: {reason:?}"
    );
    assert!(
        !reason.contains("could not be parsed statically"),
        "unexpected fragment parse failure reason: {reason:?}"
    );

    let predicate = plan_cargo_in(
        &root,
        &[
            "--changed-file",
            "crates/cases/tests/cases/predicate_cases.rs",
        ],
    );
    assert!(
        selected_files(&predicate).contains(&"crates/cases/tests/suite.rs"),
        "{predicate:#}"
    );
}

// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use super::{includes_fixture, plan_cargo, plan_cargo_in, selected_files};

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

use crate::check_json_case::case;
use crate::check_json_snapshot::assert_saved_fixture_report;

#[path = "cli_test_correspondence_contracts.rs"]
mod contracts;

#[test]
fn test_correspondence_check_json_snapshot() {
    let report = assert_saved_fixture_report(
        "test_correspondence",
        &[case(
            "layouts",
            "test-cases/rules/test-correspondence/fixture",
            ".no-mistakes.yml",
        )],
        &[],
        &[],
    );
    assert_eq!(report["layouts"]["exitCode"], 1, "{report}");
    let findings = report["layouts"]["report"]["rules"].as_array().unwrap();
    for file in [
        "rust/app/src/broken.rs",
        "rust/app/src/inline_self.rs",
        "rust/shadow/src/lib.rs",
        "rust/app/src/double_super_tests.rs",
        "rust/app/src/nested_wrong_tests.rs",
        "rust/app/src/orphan_tests.rs",
        "rust/app/src/wrong_tests.rs",
        "rust/app/tests/foreign.rs",
        "rust/app/tests/helper_only.rs",
        "rust/app/tests/scenario.rs",
        "rust/custom/spec/integration/wrong.rs",
        "ts/app/src/foreign.test.ts",
        "ts/app/src/orphan.test.ts",
        "ts/app/src/wrong.test.ts",
    ] {
        assert!(
            findings.iter().any(|finding| finding["file"] == file),
            "{file}: {report}"
        );
    }
    for file in [
        "custom/specifications/spec-grid.edge.mjs",
        "rust/app/src/child/tests.rs",
        "rust/app/src/directory_widget/tests/mod.rs",
        "rust/app/src/implementation_tests.rs",
        "rust/app/src/inline.rs",
        "rust/app/src/inline_qualified.rs",
        "rust/app/src/lib_tests.rs",
        "rust/app/src/inline_struct.rs",
        "rust/app/src/inline_matches.rs",
        "rust/app/src/inline_matches_guard.rs",
        "rust/app/src/alias.rs",
        "rust/app/src/inline_override/inline_override_tests.rs",
        "narrow/source.test.ts",
        "ts/app/src/lazy.test.tsx",
        "ts/app/src/shape.test.ts",
        "rust/app/src/widget_tests.rs",
        "rust/binary/src/bin/worker/tests.rs",
        "rust/binary/examples/demo_tests.rs",
        "rust/binary/benches/timed/tests.rs",
        "rust/binary/src/lib.rs",
        "rust/binary/src/tests.rs",
        "rust/app/src/scenario/boundary_tests.rs",
        "rust/app/src/sibling_tests.rs",
        "rust/app/tests/public_api.rs",
        "rust/app/tests/common/mod.rs",
        "rust/custom/source/engine.rs",
        "rust/custom/source/engine_tests.rs",
        "rust/custom/spec/integration/smoke.rs",
        "rust/shadow/tests/absolute.rs",
        "ts/app/__tests__/panel.unit.test.ts",
        "ts/app/src/button.test.ts",
        "ts/app/src/input.spec.ts",
        "ts/app/src/suppressed.test.ts",
    ] {
        assert!(
            findings.iter().all(|finding| finding["file"] != file),
            "{file}: {report}"
        );
    }
}

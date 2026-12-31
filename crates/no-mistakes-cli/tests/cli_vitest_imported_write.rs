// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use crate::common::{run, stdout};
use no_mistakes::tests::TestPlan;
use std::path::PathBuf;

#[test]
fn imported_vitest_writes_select_tests_or_report_fallback() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/vitest-imported-write");
    for (form, expected, fallback) in [
        ("push", vec!["added.test.ts", "base.test.ts"], false),
        ("member", vec!["added.test.ts", "base.test.ts"], false),
        ("overwrite", vec!["added.test.ts"], false),
        ("opaque", vec!["added.test.ts", "base.test.ts"], true),
        ("replace", vec!["added.test.ts"], false),
        ("labels", vec!["base.test.ts"], false),
        ("alias", vec!["base.test.ts"], false),
        ("plugins", vec!["base.test.ts"], false),
        ("later", vec!["added.test.ts", "base.test.ts"], false),
        ("index", vec!["added.test.ts", "base.test.ts"], false),
        ("computed", vec!["added.test.ts", "base.test.ts"], true),
        ("multiple", vec!["added.test.ts", "base.test.ts"], true),
        ("escape", vec!["added.test.ts", "base.test.ts"], true),
        ("list-spread", vec!["added.test.ts", "base.test.ts"], true),
        ("object-spread", vec!["added.test.ts", "base.test.ts"], true),
        ("projects", vec!["added.test.ts", "base.test.ts"], true),
        ("nested", vec!["added.test.ts", "base.test.ts"], true),
        ("conditional", vec!["added.test.ts", "base.test.ts"], true),
        ("merge", vec!["added.test.ts", "base.test.ts"], true),
        ("mixed", vec!["added.test.ts", "base.test.ts"], true),
        ("dynamic", vec!["added.test.ts", "base.test.ts"], true),
    ] {
        let output = run(&[
            "tests",
            "plan",
            "--full-suite-threshold=off",
            "vitest",
            "--root",
            root.to_str().unwrap(),
            "--config",
            &format!("forms/{form}.yml"),
            "--changed-file",
            "source.ts",
            "--format",
            "json",
        ]);
        assert!(
            output.status.success(),
            "{form}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let report: TestPlan = serde_json::from_str(&stdout(&output)).unwrap();
        let tests: Vec<_> = report
            .selected_tests
            .iter()
            .map(|test| test.test_file.as_str())
            .collect();
        assert_eq!(tests, expected, "{form}");
        assert_eq!(report.fallback_triggered, fallback, "{form}");
        let warnings: Vec<_> = report
            .warnings
            .iter()
            .map(|warning| warning.r#type.as_str())
            .collect();
        if fallback {
            assert_eq!(warnings, ["test-config-fallback"]);
        } else {
            assert!(warnings.is_empty(), "{form}: {warnings:?}");
        }
    }
}

// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use crate::common::{run, stdout};
use no_mistakes::tests::TestPlan;
use std::path::PathBuf;

#[test]
fn imported_vitest_writes_select_tests_or_report_fallback() {
    for shape in ["project", "nested"] {
        for form in [
            "element",
            "iterate",
            "spread",
            "concat",
            "slice",
            "to-sorted",
            "every",
            "filter",
            "find",
            "flat-map",
            "map",
            "some",
            "returned",
        ] {
            check_form(
                &format!("{shape}-{form}"),
                &["added.test.ts", "base.test.ts"],
                true,
            );
        }
        for form in ["includes", "index-of", "join", "length"] {
            check_form(&format!("{shape}-{form}"), &["base.test.ts"], false);
        }
    }
    for (form, expected, fallback) in [
        (
            "isolated-project",
            vec!["added.test.ts", "base.test.ts"],
            true,
        ),
        ("generator", vec!["added.test.ts", "base.test.ts"], true),
        (
            "generator-expression",
            vec!["added.test.ts", "base.test.ts"],
            true,
        ),
        (
            "generator-local",
            vec!["added.test.ts", "base.test.ts"],
            true,
        ),
        ("object-field", vec!["added.test.ts", "base.test.ts"], true),
        (
            "parameter-pattern",
            vec!["added.test.ts", "base.test.ts"],
            true,
        ),
        (
            "mixed-elements",
            vec!["added.test.ts", "base.test.ts"],
            true,
        ),
        ("regex-field", vec!["added.test.ts", "base.test.ts"], true),
        ("regex-element", vec!["added.test.ts", "base.test.ts"], true),
        ("primitive-elements", vec!["base.test.ts"], false),
        ("computed-push", vec!["added.test.ts", "base.test.ts"], true),
        (
            "computed-method",
            vec!["added.test.ts", "base.test.ts"],
            true,
        ),
        (
            "delete-element",
            vec!["added.test.ts", "base.test.ts"],
            true,
        ),
        ("assign-list", vec!["added.test.ts", "base.test.ts"], true),
        ("reflect-set", vec!["added.test.ts", "base.test.ts"], true),
        (
            "reflect-delete",
            vec!["added.test.ts", "base.test.ts"],
            true,
        ),
        ("destructure", vec!["added.test.ts", "base.test.ts"], true),
        ("forward-list", vec!["added.test.ts", "base.test.ts"], true),
        ("store-list", vec!["added.test.ts", "base.test.ts"], true),
        ("capture-list", vec!["added.test.ts", "base.test.ts"], true),
        ("kept-list", vec!["added.test.ts", "base.test.ts"], true),
        ("return-list", vec!["added.test.ts", "base.test.ts"], true),
        ("copy-list", vec!["base.test.ts"], false),
        ("read-element", vec!["base.test.ts"], false),
        ("read-length", vec!["base.test.ts"], false),
        ("read-method", vec!["base.test.ts"], false),
        (
            "reassign-named",
            vec!["added.test.ts", "base.test.ts"],
            true,
        ),
        (
            "reassign-default",
            vec!["added.test.ts", "base.test.ts"],
            true,
        ),
        ("old-array", vec!["added.test.ts", "base.test.ts"], true),
        ("default-write", vec!["added.test.ts", "base.test.ts"], true),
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
        ("arg-object", vec!["added.test.ts", "base.test.ts"], true),
        (
            "arg-mutation-read",
            vec!["added.test.ts", "base.test.ts"],
            true,
        ),
        (
            "arg-mutation-write",
            vec!["added.test.ts", "base.test.ts"],
            true,
        ),
        ("arg-literal-read", vec!["base.test.ts"], false),
        (
            "callback-third-param",
            vec!["added.test.ts", "base.test.ts"],
            true,
        ),
        (
            "callback-rest-param",
            vec!["added.test.ts", "base.test.ts"],
            true,
        ),
        (
            "callback-arguments",
            vec!["added.test.ts", "base.test.ts"],
            true,
        ),
        (
            "callback-named",
            vec!["added.test.ts", "base.test.ts"],
            true,
        ),
        (
            "callback-every",
            vec!["added.test.ts", "base.test.ts"],
            true,
        ),
        (
            "callback-flat-map",
            vec!["added.test.ts", "base.test.ts"],
            true,
        ),
        ("callback-two-params", vec!["base.test.ts"], false),
        ("sparse-index", vec!["added.test.ts", "base.test.ts"], true),
        ("export-named-fn", vec!["base.test.ts"], false),
        (
            "export-named-fn-write",
            vec!["added.test.ts", "base.test.ts"],
            false,
        ),
        ("export-default-fn", vec!["base.test.ts"], false),
        ("barrel-read", vec!["base.test.ts"], false),
        ("barrel-opaque", vec!["added.test.ts", "base.test.ts"], true),
        ("arg-pure-atoms", vec!["base.test.ts"], false),
        ("arg-pure-ops", vec!["base.test.ts"], false),
        ("arg-pure-calls", vec!["base.test.ts"], false),
        (
            "arg-impure-computed",
            vec!["added.test.ts", "base.test.ts"],
            true,
        ),
        (
            "arg-impure-template",
            vec!["added.test.ts", "base.test.ts"],
            true,
        ),
        (
            "arg-impure-delete",
            vec!["added.test.ts", "base.test.ts"],
            true,
        ),
        (
            "arg-impure-node-call",
            vec!["added.test.ts", "base.test.ts"],
            true,
        ),
        (
            "arg-impure-member",
            vec!["added.test.ts", "base.test.ts"],
            true,
        ),
    ] {
        check_form(form, &expected, fallback);
    }
}

fn check_form(form: &str, expected: &[&str], fallback: bool) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/vitest-imported-write");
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
    if form == "isolated-project" {
        for test in &report.selected_tests {
            let projects: Vec<_> = test
                .targets
                .iter()
                .map(|target| target.project.as_deref())
                .collect();
            assert_eq!(projects, [Some("unit")], "{form}");
        }
    }
    assert_eq!(report.fallback_triggered, fallback, "{form}");
    let warnings: Vec<_> = report
        .warnings
        .iter()
        .map(|warning| warning.r#type.as_str())
        .collect();
    if fallback
        || matches!(
            form,
            "alias" | "export-named-fn" | "export-default-fn" | "barrel-read"
        )
    {
        assert_eq!(warnings, ["test-config-fallback"], "{form}");
    } else {
        assert!(warnings.is_empty(), "{form}: {warnings:?}");
    }
}

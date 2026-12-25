// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use crate::common::{run, stdout};
use std::path::PathBuf;

fn fixture() -> String {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/test-plan/playwright-uncertain-ids/fixture");
    no_mistakes::codebase::ts_resolver::normalize_path(&root)
        .to_str()
        .unwrap()
        .to_owned()
}

#[test]
fn a_plan_keeps_the_spec_of_every_id_an_element_may_get() {
    for (component, spec) in [
        ("row", Some("tests/e2e/row.spec.ts")),
        ("card", Some("tests/e2e/card.spec.ts")),
        ("kind", Some("tests/e2e/kind.spec.ts")),
        ("current", Some("tests/e2e/current.spec.ts")),
        ("tab", Some("tests/e2e/tab.spec.ts")),
        ("hidden", Some("tests/e2e/hidden.spec.ts")),
        ("early", Some("tests/e2e/early.spec.ts")),
        ("late", Some("tests/e2e/late.spec.ts")),
        ("own", Some("tests/e2e/own.spec.ts")),
        ("appended", Some("tests/e2e/appended.spec.ts")),
        ("looped", Some("tests/e2e/looped.spec.ts")),
        ("defaulted", Some("tests/e2e/defaulted.spec.ts")),
        ("hoisted", Some("tests/e2e/hoisted.spec.ts")),
        ("getter", Some("tests/e2e/getter.spec.ts")),
        // Not `replaced.spec.ts`, which reads the string that is written over.
        ("drafted", Some("tests/e2e/drafted.spec.ts")),
        // Its element never gets either string that the spec reads.
        ("plain", None),
    ] {
        let output = run(&[
            "tests",
            "plan",
            "playwright",
            "--root",
            &fixture(),
            "--changed-file",
            &format!("web/components/{component}.tsx"),
            "--format",
            "json",
        ]);
        assert!(output.status.success(), "{component}");
        let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
        let selected: Vec<_> = plan["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|test| test["test_file"].as_str().unwrap())
            .collect();
        assert_eq!(selected, Vec::from_iter(spec), "{component}");
    }
}

/// Exit code, findings and advisories of the coverage rule for one policy.
fn coverage(config: &str) -> (Option<i32>, usize, usize) {
    let output = run(&[
        "check",
        "--root",
        &fixture(),
        "--config",
        config,
        "--format",
        "json",
    ]);
    let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    let count = |key: &str| {
        let rows = report[key].as_array().map(Vec::as_slice).unwrap_or_default();
        for row in rows {
            let message = row["message"].as_str().unwrap();
            assert!(message.contains("is unanalyzable: a call, a computed key or"), "{message}");
        }
        rows.len()
    };
    (
        output.status.code(),
        count("rules"),
        count("advisories"),
    )
}

#[test]
fn a_value_an_element_may_not_get_follows_the_unanalyzable_option() {
    // `kind-a` and `tab-other` have no spec. A map member is sure to be one of
    // the values, so the fixture leaves `tab-other` to its own spec.
    assert_eq!(coverage(".unanalyzable-report.yml"), (Some(1), 1, 0));
    assert_eq!(coverage(".unanalyzable-advise.yml"), (Some(0), 0, 1));
    assert_eq!(coverage(".unanalyzable-ignore.yml"), (Some(0), 0, 0));
}

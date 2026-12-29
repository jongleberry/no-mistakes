// no-mistakes-disable-file test-correspondence: CLI subprocess tests exercise the compiled binary
use crate::common::{fixture, run, stdout};
use serde_json::{json, Value};

fn report(case: &str, args: &[&str]) -> Value {
    let root = fixture("newest-tool-versions").join(case);
    let output = run(&[
        args,
        &[
            "--root",
            root.to_str().unwrap(),
            "--format",
            "json",
            "--lock-timeout",
            "0",
        ],
    ]
    .concat());
    let report: Value = serde_json::from_str(&stdout(&output)).unwrap_or_else(|error| {
        panic!(
            "{case}: {error}: {}",
            String::from_utf8_lossy(&output.stderr)
        )
    });
    assert_eq!(output.status.success(), case != "counts", "{report}");
    assert_eq!(report["warnings"], json!([]), "{report}");
    report
}

fn vitest(case: &str, changed: &str) -> Value {
    let plan = report(
        case,
        &[
            "tests",
            "plan",
            "vitest",
            "--full-suite-threshold=off",
            "--changed-file",
            changed,
        ],
    );
    assert_eq!(plan["fallback_triggered"], false, "{plan}");
    plan
}

#[test]
fn vitest_project_defaults_follow_the_runner_major() {
    assert_eq!(vitest("shadow", "value.ts")["selected_tests"], json!([]));
    for (case, changed, test, name) in [
        ("nested", "pkg/a.unit.ts", "pkg/a.unit.ts", "pkg (unit)"),
        ("inherit", "setup.ts", "a.test.ts", "unit"),
        ("alias", "value.ts", "a.test.ts", "unit"),
    ] {
        let plan = vitest(case, changed);
        assert_eq!(
            plan["execution_targets"][0]["test_files"],
            json!([test]),
            "{plan}"
        );
        assert_eq!(plan["execution_targets"][0]["project"], name);
        assert_eq!(
            vitest(&format!("{case}-v4"), changed)["selected_tests"],
            json!([])
        );
    }
    assert_eq!(
        vitest("explicit-v4", "value.ts")["execution_targets"][0]["test_files"],
        json!(["a.test.ts"])
    );
    assert_eq!(
        vitest("independent", "base.ts")["execution_targets"][0]["project"],
        "named"
    );
    assert_eq!(
        vitest("independent", "setup.ts")["selected_tests"],
        json!([])
    );
}

#[test]
fn nested_vitest_projects_keep_their_package_and_individual_filters() {
    for (changed, name) in [
        ("pkg/a.unit.ts", "library (unit)"),
        ("pkg/b.api.ts", "library (api)"),
    ] {
        for case in ["siblings", "spread"] {
            let plan = vitest(case, changed);
            assert_eq!(
                plan["execution_targets"].as_array().unwrap().len(),
                1,
                "{plan}"
            );
            assert_eq!(plan["execution_targets"][0]["project"], name);
        }
    }
}

#[test]
fn next_proxy_matches_the_configured_suffix_at_the_project_boundary() {
    for (changed, expected) in [
        ("proxy.page.js", true),
        ("src/proxy.page.js", true),
        ("apps/shop/proxy.page.js", true),
        ("apps/dynamic/proxy.page.js", true),
        ("apps/wrapped/proxy.page.js", true),
        ("apps/object/proxy.page.js", true),
        ("apps/array/proxy.page.js", true),
        ("apps/computed/proxy.page.js", true),
        ("apps/variable/proxy.page.js", true),
        ("lib/proxy.page.js", false),
        ("proxy.other.js", false),
    ] {
        let plan = report(
            "n",
            &[
                "tests",
                "plan",
                "playwright",
                "--global-config-fallback",
                "true",
                "--changed-file",
                changed,
            ],
        );
        assert_eq!(plan["fallback_triggered"], expected, "{plan}");
        if changed.starts_with("apps/") && !changed.starts_with("apps/shop/") {
            assert!(plan.to_string().contains("Cannot verify whether"), "{plan}");
        }
    }
}

#[test]
fn playwright_retry_lists_use_the_maximum_and_retain_unknown_counts() {
    // The snapshot covers both list mutations and writes through a named entry.
    let args = ["check", "--only", "test-no-retries"];
    assert_eq!(report("pw", &args)["rules"], json!([]));
    insta::assert_snapshot!(
        serde_json::to_string_pretty(&report("counts", &args)["rules"]).unwrap()
    );
}

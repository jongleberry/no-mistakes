use super::{fixture, planned_tests, run, saved};
use serde_json::json;

fn assert_plan(name: &str, expected: &[&str]) {
    let root = saved("dynamic-planning");
    for role in ["worker", "processor"] {
        let changed = format!("src/{name}-{role}.ts");
        let plan = run(
            &root,
            &["tests", "plan", "vitest", "--changed-file", &changed],
        );
        assert_eq!(plan["fallback_triggered"], false);
        assert_eq!(planned_tests(&plan), expected, "{changed}");
    }
}

#[test]
fn dynamic_producer_reaches_each_job_but_distinct_literals_stay_separate() {
    assert_plan("send", &["src/dynamic.test.ts", "src/send.test.ts"]);
    assert_plan("archive", &["src/archive.test.ts", "src/dynamic.test.ts"]);
}

#[test]
fn dynamic_dispatch_reaches_all_producers_on_its_queue_only() {
    assert_plan(
        "dynamic",
        &[
            "src/archive.test.ts",
            "src/dynamic.test.ts",
            "src/send.test.ts",
        ],
    );
}

#[test]
fn alternative_processors_have_direct_planning_edges() {
    let root = saved("dynamic-planning");
    for (changed, producer) in [
        ("src/choice-known.ts", "src/dynamic.test.ts"),
        ("src/choice-unknown.ts", "src/archive.test.ts"),
    ] {
        let plan = run(
            &root,
            &["tests", "plan", "vitest", "--changed-file", changed],
        );
        let tests = plan["selected_tests"].as_array().unwrap();
        assert!(
            tests.iter().any(
                |test| test["test_file"] == producer && test["reasons"][0]["via"][0] == "queue"
            ),
            "{plan}"
        );
    }
}

/// `backfill.test.ts` runs the changed worker's job through a producer outside
/// `enqueues`. The graph commands leave that producer out, but no plan may lose
/// its test.
#[test]
fn queue_file_scope_does_not_narrow_test_plans() {
    let root = fixture();
    let worker = "jobs/src/processors.mts";
    let dependents = run(&root, &["dependents", worker]).to_string();
    assert!(dependents.contains("api/src/send.test.ts"), "{dependents}");
    assert!(!dependents.contains("backfill"), "{dependents}");

    for args in [
        &[
            "tests",
            "plan",
            "vitest",
            "--full-suite-threshold=off",
            "--changed-file",
            worker,
        ][..],
        &[
            "tests",
            "plan",
            "--full-suite-threshold=off",
            "--changed-file",
            worker,
        ],
        &["tests", "impact", worker],
    ] {
        let plan = run(&root, args);
        assert_eq!(
            planned_tests(&plan),
            ["api/scripts/backfill.test.ts", "api/src/send.test.ts"],
            "{args:?}"
        );
        assert_eq!(plan["warnings"], json!([]), "{args:?}");
    }
}

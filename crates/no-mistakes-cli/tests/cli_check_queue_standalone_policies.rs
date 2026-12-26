//! Every queue policy with its own `queues` key runs in `check` without producer
//! or worker globs.
use serde_json::Value;
use std::path::PathBuf;

fn locations(rows: &Value, key: &str) -> Vec<(String, String, u64)> {
    rows.as_array()
        .unwrap()
        .iter()
        .map(|row| {
            (
                row[key].as_str().unwrap().to_string(),
                row["file"].as_str().unwrap().to_string(),
                row["line"].as_u64().unwrap(),
            )
        })
        .collect()
}

#[test]
fn standalone_queue_policies_check_json_snapshot() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/check/queue-standalone-policies");
    let config = |name: &str| root.join("configs").join(name);
    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "queue_standalone_policies",
        &[
            ("both", root.clone(), PathBuf::new()),
            (
                "printed-retention",
                root.clone(),
                config("printed-retention.yml"),
            ),
            (
                "printed-job-state",
                root.clone(),
                config("printed-job-state.yml"),
            ),
            (
                "test-files-excluded",
                root.clone(),
                config("test-files-excluded.yml"),
            ),
            (
                "test-files-included",
                root.clone(),
                config("test-files-included.yml"),
            ),
            (
                "cluster-without-globs",
                root.clone(),
                config("cluster-without-globs.yml"),
            ),
            ("producer-globs", root.clone(), config("producer-globs.yml")),
            ("turned-off", root.clone(), config("turned-off.yml")),
            (
                "nothing-required",
                root.clone(),
                config("nothing-required.yml"),
            ),
        ],
        &[],
        &["--include-suppressed"],
    );
    let queues = |name: &str| locations(&reports[name]["report"]["queues"], "kind");
    let retention = |file: &str, line| ("unbounded-job-retention".into(), file.into(), line);

    assert_eq!(
        queues("both"),
        [
            retention("scripts/backfill.ts", 6),
            retention("src/orders.ts", 6),
            retention("tests/orders.test.ts", 6),
        ]
    );
    let both = &reports["both"]["report"];
    let advisories = locations(&both["advisories"], "rule");
    assert_eq!(
        advisories,
        [
            ("queues-check".into(), "apps/admin/retry.ts".into(), 5),
            ("queues-check".into(), "src/orders.ts".into(), 11),
        ]
    );
    let warnings = both["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 2, "{warnings:?}");
    assert_eq!(both["suppressed"].as_array().unwrap().len(), 2);

    assert_eq!(
        queues("printed-retention"),
        [
            retention("src/orders.ts", 6),
            retention("tests/orders.test.ts", 6),
        ]
    );
    let job_state = &reports["printed-job-state"];
    assert_eq!(job_state["exitCode"], 0);
    assert_eq!(
        locations(&job_state["report"]["advisories"], "file").len(),
        1
    );
    assert_eq!(
        queues("test-files-excluded"),
        [
            retention("scripts/backfill.ts", 6),
            retention("src/orders.ts", 6),
        ]
    );
    assert_eq!(queues("test-files-included"), queues("both"));
    assert_eq!(queues("cluster-without-globs"), queues("both"));
    // Producer globs still opt into every queue finding.
    assert!(queues("producer-globs")
        .iter()
        .any(|(kind, _, _)| kind == "unmatched-producer"));
    for name in ["turned-off", "nothing-required"] {
        assert_eq!(reports[name]["exitCode"], 0, "{name}");
        assert!(queues(name).is_empty(), "{name}");
    }
}

/// Without globs, `check` also audits the policies' own `allowPaths` entries.
#[test]
fn standalone_queue_stale_allow_paths_check_json_snapshot() {
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/check/queue-allow-audit");
    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "queue_standalone_stale_allow_paths",
        &[
            ("advise", root.clone(), root.join("no-globs.yml")),
            ("report", root.clone(), root.join("no-globs-report.yml")),
        ],
        &[],
        &[],
    );
    for (name, exit_code, group) in [("advise", 0, "advisories"), ("report", 1, "rules")] {
        assert_eq!(reports[name]["exitCode"], exit_code, "{name}");
        let stale = locations(&reports[name]["report"][group], "target");
        let targets: Vec<_> = stale.iter().map(|(target, _, _)| target.as_str()).collect();
        assert_eq!(targets, ["fixed/clean.ts", "fixed/clean.ts"], "{name}");
    }
}

#[test]
fn standalone_queue_options_check_json_snapshot() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/check/queue-standalone-options");
    let config = |name: &str| root.join("configs").join(name);
    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "queue_standalone_options",
        &[
            ("all", root.clone(), PathBuf::new()),
            (
                "required-options",
                root.clone(),
                config("required-options.yml"),
            ),
            (
                "required-by-queue",
                root.clone(),
                config("required-by-queue.yml"),
            ),
            ("exempt-queue", root.clone(), config("exempt-queue.yml")),
            ("single-flight", root.clone(), config("single-flight.yml")),
            ("with-retention", root.clone(), config("with-retention.yml")),
            ("empty-lists", root.clone(), config("empty-lists.yml")),
            ("empty-globs", root.clone(), config("empty-globs.yml")),
            ("producer-globs", root.clone(), config("producer-globs.yml")),
        ],
        &[],
        &["--include-suppressed"],
    );
    let queues = |name: &str| locations(&reports[name]["report"]["queues"], "kind");
    let missing = |file: &str, line| ("missing-job-option".into(), file.into(), line);
    let single_flight = (
        "single-flight-ordering".into(),
        "src/maintenance.ts".into(),
        8,
    );

    assert_eq!(
        queues("all"),
        [
            missing("src/mail.ts", 12),
            single_flight.clone(),
            missing("src/orders.ts", 6),
        ]
    );
    // `enqueues: []` and `workers: []` name no files, and these policies need none.
    assert_eq!(reports["empty-globs"]["report"], reports["all"]["report"]);
    assert_eq!(queues("required-options"), [missing("src/orders.ts", 6)]);
    assert_eq!(queues("required-by-queue"), [missing("src/mail.ts", 12)]);
    assert_eq!(queues("single-flight"), [single_flight]);
    let warnings = &reports["single-flight"]["report"]["warnings"];
    assert_eq!(warnings.as_array().unwrap().len(), 1, "{warnings}");
    assert!(
        queues("with-retention").contains(&missing("src/orders.ts", 6)),
        "a second policy must not hide the first"
    );
    for name in ["exempt-queue", "empty-lists"] {
        assert_eq!(reports[name]["exitCode"], 0, "{name}");
        assert!(queues(name).is_empty(), "{name}");
    }
    // Producer globs still opt into every queue finding.
    assert!(queues("producer-globs")
        .iter()
        .any(|(kind, _, _)| kind == "unmatched-producer"));
}

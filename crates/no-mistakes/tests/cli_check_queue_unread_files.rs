//! A file that does not parse never hides the queue findings of other files.
//! With producer or worker globs it always makes `check` incomplete. When only
//! the policies run, it does so only when it can change their answer.
use serde_json::Value;
use std::path::PathBuf;

fn root(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/check/queue-unread-files")
        .join(name)
}

fn findings(report: &Value) -> Vec<(&str, &str)> {
    let mut found = report["report"]["queues"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| (row["kind"].as_str().unwrap(), row["file"].as_str().unwrap()))
        .collect::<Vec<_>>();
    found.sort_unstable();
    found
}

fn incomplete(report: &Value) -> Vec<&str> {
    report["report"]["incomplete"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|row| row["consumer"] == "queues")
        .map(|row| row["file"].as_str().unwrap())
        .collect()
}

fn warned(report: &Value, text: &str) -> usize {
    report["report"]["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|warning| warning.as_str().unwrap().contains(text))
        .count()
}

const ORDERS: (&str, &str) = ("missing-job-option", "src/orders.ts");

/// The shared facts hold nothing for `.js`, `.mjs` and `.cjs` files with JSX.
/// `CancelButton.js` suppresses its finding.
#[test]
fn queue_policies_read_jsx_in_javascript_files_check_json_snapshot() {
    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "queue_unread_javascript_jsx",
        &[("jsx", root("javascript-jsx"), PathBuf::new())],
        &[],
        &[],
    );
    let report = &reports["jsx"];
    assert_eq!(
        findings(report),
        [
            ORDERS,
            ("missing-job-option", "src/receipts.ts"),
            ("missing-job-option", "web/RetryButton.js"),
        ]
    );
    assert!(incomplete(report).is_empty(), "{report}");
    assert_eq!(warned(report, ""), 0, "{report}");
}

#[test]
fn queue_policies_warn_about_unrelated_unread_files_check_json_snapshot() {
    let unrelated = root("unrelated");
    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "queue_unread_unrelated",
        &[
            ("all-policies", unrelated.clone(), PathBuf::new()),
            (
                "nothing-to-report",
                unrelated.clone(),
                unrelated.join("configs/job-state-only.yml"),
            ),
        ],
        &[],
        &[],
    );
    let all = &reports["all-policies"];
    let kinds = findings(all);
    for kind in [
        "missing-job-option",
        "single-flight-ordering",
        "unbounded-job-retention",
    ] {
        assert!(kinds.iter().any(|(found, _)| *found == kind), "{all}");
    }
    assert_eq!(
        all["report"]["advisories"].as_array().unwrap().len(),
        1,
        "{all}"
    );
    assert_eq!(reports["nothing-to-report"]["exitCode"], 0);
    for name in ["all-policies", "nothing-to-report"] {
        let report = &reports[name];
        assert!(incomplete(report).is_empty(), "{name}: {report}");
        assert_eq!(warned(report, "does not parse"), 2, "{name}: {report}");
    }
}

#[test]
fn queue_policies_stay_incomplete_for_related_unread_files_check_json_snapshot() {
    let cases = [
        ("names-library", "src/refunds.ts"),
        ("imports-queue", "src/refunds.ts"),
        ("imports-default", "src/refunds.ts"),
        ("read-from", "src/legacy.ts"),
        ("names-queue", "src/invoices.ts"),
        ("wrapper-name", "src/queue-names.ts"),
    ];
    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "queue_unread_related",
        &cases.map(|(name, _)| (name, root(name), PathBuf::new())),
        &[],
        &[],
    );
    for (name, file) in cases {
        let report = &reports[name];
        assert_eq!(report["exitCode"], 1, "{name}");
        assert_eq!(incomplete(report), [file], "{name}: {report}");
        assert!(findings(report).contains(&ORDERS), "{name}: {report}");
        assert_eq!(warned(report, "does not parse"), 0, "{name}: {report}");
    }
    // The unread file can hold the defaults of a queue that is only named.
    let by_name = &reports["names-queue"];
    assert_eq!(findings(by_name), [ORDERS]);
    assert_eq!(
        warned(by_name, "missing-job-option was not judged"),
        2,
        "{by_name}"
    );
}

/// `outside.yml` has no glob for the broken component. `imports` breaks a file
/// of job names and two processor files.
#[test]
fn queue_globs_stay_incomplete_for_every_unread_file_check_json_snapshot() {
    let cases = [
        ("with-globs", "", vec!["web/Address.tsx"], 1),
        ("with-globs", "outside.yml", vec!["web/Address.tsx"], 1),
        (
            "with-globs-imports",
            "",
            vec![
                "src/job-names.ts",
                "src/processors/labels.ts",
                "src/processors/receipts.ts",
            ],
            0,
        ),
    ];
    let names = ["inside", "outside", "imports"];
    let runs = [0, 1, 2].map(|index| {
        let (directory, config, ..) = &cases[index];
        let root = root(directory);
        let config = if config.is_empty() {
            PathBuf::new()
        } else {
            root.join(config)
        };
        (names[index], root, config)
    });
    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "queue_unread_with_globs",
        &runs,
        &[],
        &[],
    );
    for (name, (_, _, files, unmatched_producers)) in names.into_iter().zip(cases) {
        let report = &reports[name];
        assert_eq!(report["exitCode"], 1, "{name}");
        assert_eq!(incomplete(report), files, "{name}: {report}");
        assert_eq!(findings(report), [ORDERS], "{name}: {report}");
        assert_eq!(
            warned(report, "unmatched-producer was not judged"),
            unmatched_producers,
            "{name}: {report}"
        );
    }
}

/// `src/legacy.ts` parses in the `fixed` run and disproves each kind that the
/// `broken` run gives as a warning.
#[test]
fn queue_findings_that_an_unread_file_can_disprove_are_warnings_check_json_snapshot() {
    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "queue_unread_disproved",
        &[
            ("broken", root("with-globs-disproved"), PathBuf::new()),
            ("fixed", root("with-globs-disproved-fixed"), PathBuf::new()),
        ],
        &[],
        &[],
    );
    let (broken, fixed) = (&reports["broken"], &reports["fixed"]);
    assert_eq!(incomplete(broken), ["src/legacy.ts"]);
    assert!(incomplete(fixed).is_empty(), "{fixed}");
    let still_reported = findings(fixed);
    for kind in [
        "missing-job-option",
        "mixed-priority",
        "shared-queue-rate-limit",
        "unmatched-producer",
        "unmatched-worker",
    ] {
        let text = format!("{kind} was not judged because src/legacy.ts could not be read");
        assert_ne!(warned(broken, &text), 0, "{kind}: {broken}");
        assert!(
            still_reported.iter().all(|(found, _)| *found != kind),
            "{kind}: {fixed}"
        );
    }
    assert_eq!(
        warned(
            broken,
            "unbounded-job-retention was not judged because src/"
        ),
        2,
        "{broken}"
    );
    // These hold whatever the unread file contains.
    let kept = [
        ("queue-cycle", "src/billing.ts"),
        ("unbounded-job-retention", "src/orders.ts"),
        ("worker-rate-limit-per-process", "src/emails.ts"),
    ];
    assert_eq!(findings(broken), kept, "{broken}");
    assert_eq!(still_reported, kept, "{fixed}");
}

/// Each form that takes a queue or its name from another file.
#[test]
fn queue_policies_follow_imports_to_unread_files_check_json_snapshot() {
    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "queue_unread_import_forms",
        &[("forms", root("read-from-forms"), PathBuf::new())],
        &[],
        &[],
    );
    let report = &reports["forms"];
    let mut files = incomplete(report);
    files.sort_unstable();
    assert_eq!(
        files,
        [
            "src/legacy/copied.ts",
            "src/legacy/default.ts",
            "src/legacy/held-default.ts",
            "src/legacy/listed.ts",
            "src/legacy/namespace.ts",
            "src/legacy/queue-name.ts",
            "src/legacy/star.ts",
            "src/legacy/worker-name.ts",
        ]
    );
    // `known.ts` declares the queue itself, so its `export *` hides nothing.
    assert_eq!(warned(report, "src/legacy/unused.ts"), 1, "{report}");
    assert_eq!(findings(report), [ORDERS]);
}

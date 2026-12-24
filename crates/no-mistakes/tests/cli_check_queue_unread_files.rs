//! A file that does not parse never hides the queue findings of other files.
//! It makes `check` incomplete only when it can change the answer.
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
            (
                "outside-the-globs",
                root("with-globs"),
                root("with-globs").join("outside.yml"),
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
    assert!(findings(&reports["outside-the-globs"]).contains(&ORDERS));
    for (name, files) in [
        ("all-policies", 2),
        ("nothing-to-report", 2),
        ("outside-the-globs", 1),
    ] {
        let report = &reports[name];
        assert!(incomplete(report).is_empty(), "{name}: {report}");
        assert_eq!(warned(report, "does not parse"), files, "{name}: {report}");
    }
}

#[test]
fn queue_policies_stay_incomplete_for_related_unread_files_check_json_snapshot() {
    let cases = [
        ("names-library", "src/refunds.ts"),
        ("imports-queue", "src/refunds.ts"),
        ("read-from", "src/legacy.ts"),
        ("names-queue", "src/invoices.ts"),
        ("with-globs", "web/Address.tsx"),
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
    // Only the unread file can define the `invoices` queue and its defaults.
    let by_name = &reports["names-queue"];
    assert_eq!(
        findings(by_name),
        [("missing-job-option", "src/checkout.ts"), ORDERS]
    );
    assert_eq!(
        warned(by_name, "missing-job-option was not judged"),
        1,
        "{by_name}"
    );
    // The unread file can hold the worker of the `orders` queue.
    let globs = &reports["with-globs"];
    assert_eq!(findings(globs), [ORDERS]);
    assert_eq!(
        warned(globs, "unmatched-producer was not judged"),
        1,
        "{globs}"
    );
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

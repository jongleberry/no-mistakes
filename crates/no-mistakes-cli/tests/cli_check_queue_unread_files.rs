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

/// JSX in `.js`, `.mjs` and `.cjs` files is read like in a `.jsx` file.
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
            2,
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
    // The enqueue sets one option itself. The defaults can set the other one.
    let unset = "removeOnFail unset";
    let part = "unbounded-job-retention was not judged for missing options because src/";
    assert_eq!((warned(broken, part), warned(fixed, part)), (1, 0));
    assert!(!broken["report"]["queues"].to_string().contains(unset));
    // These hold whatever the unread file contains.
    let kept = [
        ("queue-cycle", "src/billing.ts"),
        ("unbounded-job-retention", "src/orders.ts"),
        ("worker-rate-limit-per-process", "src/emails.ts"),
    ];
    assert_eq!(findings(broken), kept, "{broken}");
    // The inline default imported by recount has no retention defaults.
    let mut fixed_findings = kept.to_vec();
    fixed_findings.push(("unbounded-job-retention", "src/recount.ts"));
    fixed_findings.sort_unstable();
    assert_eq!(still_reported, fixed_findings, "{fixed}");
}

/// One unread file for each kind of value that queue code imports. The run with
/// the `fixed` files shows which of them can change the answer of a policy.
#[test]
fn queue_policies_follow_each_kind_of_imported_value_check_json_snapshot() {
    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "queue_unread_imported_values",
        &[
            ("broken", root("imported-values"), PathBuf::new()),
            ("fixed", root("imported-values-fixed"), PathBuf::new()),
        ],
        &[],
        &[],
    );
    let (broken, fixed) = (&reports["broken"], &reports["fixed"]);
    let letters = ("missing-job-option", "src/letters.ts");
    // Two jobs call one imported function, whatever its file holds.
    let uploads = ("single-flight-ordering", "src/uploads.ts");
    assert_eq!(findings(broken), [letters, ORDERS, uploads], "{broken}");
    let exports = ("single-flight-ordering", "src/exports.ts");
    let tenants = ("single-flight-ordering", "src/tenants.ts");
    let riders = ("missing-job-option", "src/riders.ts");
    assert_eq!(
        findings(fixed),
        [letters, ORDERS, riders, exports, tenants, uploads],
        "{fixed}"
    );
    let mut files = incomplete(broken);
    files.sort_unstable();
    assert_eq!(
        files,
        [
            "src/legacy/job-names.ts",
            "src/legacy/plain-default.ts",
            "src/legacy/riders.ts",
            "src/legacy/sweeps.ts",
        ]
    );
    // The policies judge these three alike when their files parse.
    for name in ["case-names", "ordering-keys", "wrapper-jobs"] {
        let file = format!("src/legacy/{name}.ts:1 the queue checks skipped this file");
        assert_eq!(warned(broken, &file), 1, "{name}: {broken}");
    }
}

/// The workers of the Ruby and the Go job are links to files that do not exist.
#[test]
fn queue_globs_count_unread_files_of_other_languages_check_json_snapshot() {
    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "queue_unread_languages",
        &[("workers", root("with-globs-languages"), PathBuf::new())],
        &[],
        &[],
    );
    let report = &reports["workers"];
    let (ruby, go) = ("mail/app/workers/welcome_worker.rb", "reports/handler.go");
    let mut files = incomplete(report);
    files.sort_unstable();
    files.dedup();
    assert_eq!(files, [ruby, go], "{report}");
    assert_eq!(findings(report), [ORDERS], "{report}");
    let text = format!("unmatched-producer was not judged because {ruby}, {go} could not be read");
    assert_eq!(warned(report, &text), 3, "{report}");
}

/// The policies do not judge test files unless `queues.includeTests` says so.
#[test]
fn queue_policies_say_why_a_test_file_is_skipped_check_json_snapshot() {
    let tests = root("test-files");
    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "queue_unread_test_files",
        &[
            ("skipped", tests.clone(), PathBuf::new()),
            ("included", tests.clone(), tests.join("include-tests.yml")),
        ],
        &[],
        &[],
    );
    let (skipped, included) = (&reports["skipped"], &reports["included"]);
    assert_eq!(warned(skipped, "unless queues.includeTests"), 1);
    assert_eq!(warned(skipped, "No link to a queue"), 0, "{skipped}");
    assert!(incomplete(skipped).is_empty(), "{skipped}");
    assert_eq!(incomplete(included), ["src/orders.test.ts"]);
    for report in [skipped, included] {
        assert_eq!(findings(report), [ORDERS], "{report}");
    }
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
    // The unread file holds only the name of the queue in `invoices.ts`, whose
    // defaults are known to be empty.
    let invoices = ("missing-job-option", "src/invoices.ts");
    assert_eq!(findings(report), [invoices, ORDERS]);
}

/// Two namespace imports have a member `parcels`. Only the one that the enqueue
/// names can hold its queue.
#[test]
fn queue_policies_follow_the_namespace_that_the_enqueue_names_check_json_snapshot() {
    let (related, unrelated) = (
        "namespaces-shared-member",
        "namespaces-shared-member-unrelated",
    );
    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "queue_unread_namespaces",
        &[related, unrelated].map(|name| (name, root(name), PathBuf::new())),
        &[],
        &[],
    );
    let (related, unrelated) = (&reports[related], &reports[unrelated]);
    assert_eq!(incomplete(related), ["src/queues.ts"], "{related}");
    assert_eq!(warned(related, "does not parse"), 0, "{related}");
    assert!(incomplete(unrelated).is_empty(), "{unrelated}");
    assert_eq!(warned(unrelated, "src/db.ts:1 the queue checks skipped"), 1);
    assert_eq!(findings(related), [ORDERS], "{related}");
    // The enqueue names `queues`, and that barrel re-exports the warehouse
    // queue. The module behind `queues` parses, so the enqueue is judged.
    // The broken `db` namespace is not that queue.
    let shipping = ("missing-job-option", "src/shipping.ts");
    assert_eq!(findings(unrelated), [ORDERS, shipping], "{unrelated}");
}

fn check_incomplete_and_warnings(name: &str) -> (Option<i32>, Vec<String>, usize, Value) {
    let fixture = root(name).canonicalize().unwrap();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args([
            "--lock-timeout",
            "0",
            "--jobs",
            "1",
            "check",
            "--root",
            fixture.to_str().unwrap(),
            "--format",
            "json",
        ])
        .output()
        .expect("check command");
    let body: Value = serde_json::from_slice(&output.stdout).expect("check json");
    let report = serde_json::json!({ "report": body });
    let prefix = format!("{}/", fixture.display());
    let mut files: Vec<String> = incomplete(&report)
        .into_iter()
        .map(|file| file.strip_prefix(&prefix).unwrap_or(file).to_string())
        .collect();
    files.sort_unstable();
    let warnings = warned(&report, "No link to a queue");
    (output.status.code(), files, warnings, body)
}

#[test]
fn queue_policies_stay_incomplete_when_two_star_exports_are_unread() {
    let (code, files, warnings, body) = check_incomplete_and_warnings("two-broken-stars");
    assert_eq!(code, Some(1), "{body}");
    assert_eq!(files, ["src/one.ts", "src/two.ts"], "{body}");
    assert_eq!(warnings, 0, "{body}");
}

#[test]
fn queue_policies_stay_incomplete_when_default_export_list_reexports_unread_file() {
    let (code, files, warnings, body) = check_incomplete_and_warnings("default-export-list");
    assert_eq!(code, Some(1), "{body}");
    assert_eq!(files, ["src/unread.ts"], "{body}");
    assert_eq!(warnings, 0, "{body}");
}

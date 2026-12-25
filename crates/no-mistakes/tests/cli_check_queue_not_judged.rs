use std::path::PathBuf;
use std::process::Command;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/check/queue-not-judged")
        .join(name)
}

#[test]
fn queue_policy_not_judged_check_json_snapshot() {
    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "queue_policy_not_judged",
        &[
            ("job-options", fixture("job-options"), PathBuf::new()),
            ("queue-name", fixture("queue-name"), PathBuf::new()),
            ("job-state", fixture("job-state"), PathBuf::new()),
            (
                "job-options-no-globs",
                fixture("job-options"),
                fixture("job-options/no-globs.yml"),
            ),
            (
                "queue-name-no-globs",
                fixture("queue-name"),
                fixture("queue-name/no-globs.yml"),
            ),
            (
                "job-state-no-globs",
                fixture("job-state"),
                fixture("job-state/no-globs.yml"),
            ),
        ],
        &[],
        &["--include-suppressed"],
    );
    for (case, expected) in [
        (
            "job-options",
            &[
                "queues-check: enqueue.ts:10 job options were not judged because the options object is not statically known",
                "queues-check: enqueue.ts:11 job options were not judged because defaultJobOptions is not statically known",
                "queues-check: enqueue.ts:13 job options were not judged because defaultJobOptions is ambiguous across multiple queue definitions",
            ][..],
        ),
        (
            "queue-name",
            &[
                "queues-check: enqueue.ts:8 job options were not judged because the queue name did not resolve",
                "queues-check: unnamed.ts:10 job options were not judged because the queue name did not resolve",
                "queues-check: unnamed.ts:11 job options were not judged because the queue name did not resolve",
                "queues-check: unnamed.ts:9 job options were not judged because the queue name did not resolve",
            ][..],
        ),
        (
            "job-state",
            &[
                "queues-check: factory.ts:7 job-state-as-record was not judged because the queue receiver did not resolve",
                "queues-check: imported.ts:6 job-state-as-record was not judged because the queue receiver did not resolve",
                "queues-check: retry.ts:5 job-state-as-record was not judged because the queue receiver did not resolve",
            ][..],
        ),
    ] {
        // The policy's own key is enough: `check` needs no producer globs.
        for case in [case.to_string(), format!("{case}-no-globs")] {
            let result = &reports[&case];
            assert_eq!(result["exitCode"], 0, "{case}: {result}");
            let report = &result["report"];
            assert_eq!(report["warnings"], serde_json::json!(expected), "{case}");
            assert_eq!(report["queues"], serde_json::json!([]), "{case}");
        }
    }
    for case in ["job-options", "job-options-no-globs"] {
        let suppressed = reports[case]["report"]["suppressed"].as_array().unwrap();
        assert_eq!(suppressed.len(), 1, "{case}: {suppressed:?}");
        assert_eq!(suppressed[0]["line"], 18, "{case}");
    }
}

/// One list for every queue applies whatever the queue is called.
#[test]
fn queue_unnamed_required_options_check_json_snapshot() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/check/queue-unnamed-required-options");
    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "queue_unnamed_required_options",
        &[("default", root, PathBuf::new())],
        &[],
        &[],
    );
    let result = &reports["default"];
    assert_eq!(result["exitCode"], 1);
    let findings = result["report"]["queues"].as_array().unwrap();
    let lines: Vec<_> = findings.iter().map(|finding| &finding["line"]).collect();
    assert_eq!(lines, [12, 11, 12, 7], "{findings:?}");
    assert_eq!(
        result["report"]["warnings"],
        serde_json::json!([
            "queues-check: enqueue.ts:14 job options were not judged because the options object is not statically known",
            "queues-check: enqueue.ts:15 job options were not judged because defaultJobOptions is not statically known",
        ])
    );
}

/// `queues check` names these calls only on request.
#[test]
fn queue_policy_not_judged_stays_out_of_plain_queues_check() {
    for (case, message) in [
        ("job-options", "job options were not judged"),
        ("queue-name", "the queue name did not resolve"),
        ("job-state", "the queue receiver did not resolve"),
    ] {
        let run = |args: &[&str]| {
            let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
                .args(["--lock-timeout", "0", "queues", "check", "--root"])
                .arg(fixture(case))
                .args(["--format", "json"])
                .args(args)
                .output()
                .unwrap();
            assert_eq!(output.status.code(), Some(0), "{case}");
            (
                String::from_utf8(output.stdout).unwrap(),
                String::from_utf8(output.stderr).unwrap(),
            )
        };
        let (stdout, stderr) = run(&[]);
        assert_eq!(stdout.trim(), "[]", "{case}");
        assert_eq!(stderr, "", "{case}");
        let (stdout, stderr) = run(&["--include-diagnostics"]);
        assert!(stdout.contains(message), "{case}: {stdout}");
        assert!(stderr.contains(message), "{case}: {stderr}");
    }
}

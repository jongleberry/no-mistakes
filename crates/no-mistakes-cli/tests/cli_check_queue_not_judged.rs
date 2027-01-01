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
            (
                "job-options-ignore",
                fixture("job-options"),
                fixture("job-options/unanalyzable-ignore.yml"),
            ),
            (
                "job-options-report",
                fixture("job-options"),
                fixture("job-options/unanalyzable-report.yml"),
            ),
            (
                "job-options-override",
                fixture("job-options"),
                fixture("job-options/queues-unanalyzable-override.yml"),
            ),
        ],
        &[],
        &["--include-suppressed"],
    );
    for (case, expected_lines) in [
        ("job-options", vec![10, 11, 13]),
        ("queue-name", vec![8, 10, 11, 9]),
        ("job-state", vec![7, 6, 5]),
    ] {
        // Default unanalyzable policy is `advise`: non-failing advisories, empty warnings.
        for case in [case.to_string(), format!("{case}-no-globs")] {
            let result = &reports[&case];
            assert_eq!(result["exitCode"], 0, "{case}: {result}");
            let report = &result["report"];
            assert_eq!(report["warnings"], serde_json::json!([]), "{case}");
            assert_eq!(report["queues"], serde_json::json!([]), "{case}");
            let advisories = report["advisories"].as_array().unwrap();
            assert_eq!(
                advisories.len(),
                expected_lines.len(),
                "{case}: {advisories:?}"
            );
            for advisory in advisories {
                assert_eq!(advisory["rule"], "queues-check", "{case}: {advisory}");
                assert_eq!(advisory["target"], "unanalyzable", "{case}: {advisory}");
            }
            let lines: Vec<_> = advisories
                .iter()
                .map(|item| item["line"].as_u64().unwrap())
                .collect();
            assert_eq!(lines, expected_lines, "{case}: {advisories:?}");
        }
    }
    for case in ["job-options", "job-options-no-globs"] {
        let suppressed = reports[case]["report"]["suppressed"].as_array().unwrap();
        assert_eq!(suppressed.len(), 1, "{case}: {suppressed:?}");
        assert_eq!(suppressed[0]["line"], 18, "{case}");
    }
    for case in ["job-options-ignore", "job-options-override"] {
        let result = &reports[case];
        assert_eq!(result["exitCode"], 0, "{case}: {result}");
        assert_eq!(
            result["report"]["advisories"],
            serde_json::json!([]),
            "{case}"
        );
        assert_eq!(result["report"]["queues"], serde_json::json!([]), "{case}");
        assert_eq!(
            result["report"]["warnings"],
            serde_json::json!([]),
            "{case}"
        );
    }
    let reported = &reports["job-options-report"];
    assert_eq!(reported["exitCode"], 1, "{reported}");
    assert_eq!(reported["report"]["advisories"], serde_json::json!([]));
    assert_eq!(reported["report"]["warnings"], serde_json::json!([]));
    let findings = reported["report"]["queues"].as_array().unwrap();
    assert_eq!(findings.len(), 3, "{findings:?}");
    for finding in findings {
        assert_eq!(finding["kind"], "unanalyzable", "{finding}");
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
    assert_eq!(result["report"]["warnings"], serde_json::json!([]));
    let advisories = result["report"]["advisories"].as_array().unwrap();
    assert_eq!(advisories.len(), 2, "{advisories:?}");
    assert_eq!(advisories[0]["line"], 14);
    assert_eq!(advisories[1]["line"], 15);
    for advisory in advisories {
        assert_eq!(advisory["rule"], "queues-check");
        assert_eq!(advisory["target"], "unanalyzable");
    }
}

#[test]
fn queue_factory_body_defaults_check_json_snapshot() {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/check/queue-factory-body-defaults");
    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "queue_factory_body_defaults",
        &[
            ("default-arrow", base.join("default-arrow"), PathBuf::new()),
            ("clean", base.join("clean"), PathBuf::new()),
            ("missing", base.join("missing"), PathBuf::new()),
            ("external", base.join("external"), PathBuf::new()),
        ],
        &[],
        &[],
    );
    assert_eq!(reports["default-arrow"]["exitCode"], 0, "{reports}");
    let clean = &reports["clean"];
    assert_eq!(clean["exitCode"], 0, "{clean}");
    assert_eq!(clean["report"]["queues"], serde_json::json!([]));
    assert_eq!(clean["report"]["advisories"], serde_json::json!([]));
    assert_eq!(clean["report"]["warnings"], serde_json::json!([]));

    let missing = &reports["missing"];
    assert_eq!(missing["exitCode"], 1, "{missing}");
    let findings = missing["report"]["queues"].as_array().unwrap();
    let lines: Vec<_> = findings
        .iter()
        .map(|finding| finding["line"].as_u64().unwrap())
        .collect();
    assert_eq!(lines, [8, 9], "{findings:?}");
    for finding in findings {
        assert_eq!(finding["kind"], "missing-job-option");
        assert_eq!(finding["message"], "job options missing attempts");
    }
    assert_eq!(missing["report"]["advisories"], serde_json::json!([]));
    assert_eq!(missing["report"]["warnings"], serde_json::json!([]));

    let external = &reports["external"];
    assert_eq!(external["exitCode"], 0, "{external}");
    assert_eq!(external["report"]["queues"], serde_json::json!([]));
    assert_eq!(external["report"]["warnings"], serde_json::json!([]));
    let advisories = external["report"]["advisories"].as_array().unwrap();
    assert_eq!(advisories.len(), 1, "{advisories:?}");
    assert_eq!(advisories[0]["line"], 10);
    assert_eq!(advisories[0]["rule"], "queues-check");
    assert_eq!(advisories[0]["target"], "unanalyzable");
    assert_eq!(
        advisories[0]["message"],
        "job options were not judged because defaultJobOptions is not statically known"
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

/// A factory body is read with its retention, its passed-on options and the
/// defaults of its parameters. Each clean call has a twin that is reported.
#[test]
fn queue_factory_body_forms_check_json_snapshot() {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/check/queue-factory-body-defaults");
    let names = ["retention", "passed-on", "parameter-defaults"];
    let cases = names.map(|name| (name, base.join(name), PathBuf::new()));
    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "queue_factory_body_forms",
        &cases,
        &[],
        &[],
    );
    for (case, findings, advisories, warnings) in [
        ("retention", vec![37, 23, 15], vec![], 1),
        ("passed-on", vec![25, 26, 27, 28], vec![], 0),
        ("parameter-defaults", vec![32, 33], vec![29, 30, 31], 0),
    ] {
        let report = &reports[case]["report"];
        let lines = |key: &str| -> Vec<u64> {
            let rows = report[key].as_array().unwrap();
            rows.iter()
                .map(|row| row["line"].as_u64().unwrap())
                .collect()
        };
        assert_eq!(lines("queues"), findings, "{case}: {report}");
        assert_eq!(lines("advisories"), advisories, "{case}: {report}");
        assert_eq!(
            report["warnings"].as_array().unwrap().len(),
            warnings,
            "{case}"
        );
    }
}

/// `one-object`: a factory can take one object with the name and the options.
/// `options-object`: each kind of property in the options of the body. In both,
/// `quiet.ts` sets the option and `reported.ts` does not, or not where it can be read.
#[test]
fn queue_factory_objects_check_json_snapshot() {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/check/queue-factory-body-defaults");
    for (name, snapshot, findings, advisories) in [
        (
            "one-object",
            "queue_factory_one_object",
            vec![16, 17, 18],
            vec![19, 20, 21, 22],
        ),
        (
            "options-object",
            "queue_factory_options_object",
            vec![20, 21],
            vec![18, 19, 22],
        ),
    ] {
        let reports = crate::check_json_snapshot::assert_saved_fixture_report(
            snapshot,
            &[(name, base.join(name), PathBuf::new())],
            &[],
            &[],
        );
        let report = &reports[name]["report"];
        for (key, expected) in [("queues", findings), ("advisories", advisories)] {
            let rows = report[key].as_array().unwrap();
            assert!(rows.iter().all(|row| row["file"] == "reported.ts"));
            let lines: Vec<_> = rows.iter().map(|row| row["line"].as_u64()).collect();
            let expected: Vec<_> = expected.into_iter().map(Some).collect();
            assert_eq!(lines, expected, "{name} {key}: {report}");
        }
    }
}

/// When a factory body is not read completely, what the call sets still counts:
/// `quiet.ts` stays clean, and `reported.ts` keeps its findings.
#[test]
fn queue_factory_unread_body_check_json_snapshot() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/check/queue-factory-body-defaults/unread-body");
    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "queue_factory_unread_body",
        &[("unread-body", root, PathBuf::new())],
        &[],
        &[],
    );
    let report = &reports["unread-body"]["report"];
    let lines = |key: &str, message: &str| -> Vec<u64> {
        let rows = report[key].as_array().unwrap().iter();
        let mut lines: Vec<u64> = rows
            .filter(|row| row["message"].as_str().unwrap().contains(message))
            .inspect(|row| assert_eq!(row["file"], "reported.ts", "{row}"))
            .map(|row| row["line"].as_u64().unwrap())
            .collect();
        lines.sort_unstable();
        lines
    };
    let kept: Vec<u64> = (16..=22).collect();
    assert_eq!(lines("queues", "keeps removeOnFail"), kept, "{report}");
    assert_eq!(lines("queues", "missing attempts"), [29, 30, 31, 33]);
    assert_eq!(lines("queues", "").len(), 11, "{report}");
    assert_eq!(lines("advisories", ""), [26, 27, 28, 32], "{report}");
    let warnings = report["warnings"].to_string();
    assert!(!warnings.contains("quiet.ts"), "{warnings}");
}

/// `spread-arguments`: `new Queue(...args)` can bring the options of the call.
/// `both-policies`: a key that both policies name is judged by one of them.
/// `own-retention`: a value that no call can change is reported at the body only.
/// `hidden-retention`: a later spread hides it there, so each call reports it.
#[test]
fn queue_factory_forwarding_check_json_snapshot() {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/check/queue-factory-body-defaults");
    let names = [
        "spread-arguments",
        "both-policies",
        "own-retention",
        "hidden-retention",
    ];
    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "queue_factory_forwarding",
        &names.map(|name| (name, base.join(name), PathBuf::new())),
        &[],
        &[],
    );
    for (name, findings, advisories) in [
        ("spread-arguments", vec!["reported.ts:6"], vec![15, 16]),
        (
            "both-policies",
            vec!["reported.ts:8", "reported.ts:9", "reported.ts:10"],
            vec![],
        ),
        (
            "hidden-retention",
            vec![
                "mail.ts:10",
                "mail.ts:11",
                "mail.ts:12",
                "mail.ts:13",
                "mail.ts:14",
            ],
            vec![],
        ),
        (
            "own-retention",
            vec![
                "create-queue.ts:6",
                "reported.ts:3",
                "reported.ts:6",
                "reported.ts:7",
            ],
            vec![],
        ),
    ] {
        let report = &reports[name]["report"];
        let rows = |key: &str| report[key].as_array().unwrap().iter();
        let at =
            |row: &serde_json::Value| format!("{}:{}", row["file"].as_str().unwrap(), row["line"]);
        let mut found = rows("queues").map(at).collect::<Vec<_>>();
        found.sort_by_key(|at| {
            let (file, line) = at.split_once(':').unwrap();
            (file.to_string(), line.parse::<u64>().unwrap())
        });
        assert_eq!(found, findings, "{name}: {report}");
        let open = rows("advisories")
            .map(|row| row["line"].as_u64().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(open, advisories, "{name}: {report}");
    }

    let source = std::fs::read_to_string(base.join("hidden-retention/create-queue.ts")).unwrap();
    let written = source.matches("removeOnFail: false").count();
    let reported = reports["hidden-retention"]["report"]["queues"]
        .as_array()
        .unwrap();
    assert_eq!(
        reported.len(),
        written,
        "each unbounded value needs a finding"
    );
}

/// An out-of-scope file that sorts before an in-scope file must not swallow the
/// queue's single "not judged" row.
#[test]
fn queue_not_judged_out_of_scope_file_does_not_swallow_in_scope_row() {
    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "queue_not_judged_file_scope",
        &[("scoped", fixture("scoped-queue-note"), PathBuf::new())],
        &[],
        &[],
    );
    let result = &reports["scoped"];
    assert_eq!(result["exitCode"], 1, "{result}");
    let report = &result["report"];
    assert_eq!(report["advisories"], serde_json::json!([]), "{result}");
    assert_eq!(report["warnings"], serde_json::json!([]), "{result}");
    let findings = report["queues"].as_array().unwrap();
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0]["kind"], "unanalyzable");
    assert_eq!(findings[0]["file"], "src/orders.ts");
    assert_eq!(findings[0]["line"], 4);
    assert_eq!(
        findings[0]["message"],
        "job options were not judged because defaultJobOptions is not statically known"
    );
}

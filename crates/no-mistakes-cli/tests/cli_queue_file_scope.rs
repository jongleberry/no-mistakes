//! `projects.<name>.queues.enqueues` / `workers` scope TypeScript queue files.

use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;

fn fixture() -> PathBuf {
    saved("file-scope")
}

fn saved(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/queue-ast-hop")
        .join(name)
        .join("fixture")
        .canonicalize()
        .unwrap()
}

fn run(root: &Path, args: &[&str]) -> Value {
    run_with_stderr(root, args).0
}

fn run_with_stderr(root: &Path, args: &[&str]) -> (Value, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["--lock-timeout", "0"])
        .args(args)
        .args(["--format", "json", "--root"])
        .arg(root)
        .output()
        .unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    let report = serde_json::from_slice(&output.stdout).unwrap_or_else(|_| panic!("{stderr}"));
    (report, stderr)
}

/// One `kind file:line job` line per `queues check` finding.
fn findings(config: &str) -> Vec<String> {
    findings_in(&fixture(), config)
}

fn findings_in(root: &Path, config: &str) -> Vec<String> {
    let report = run(root, &["queues", "check", "--config", config]);
    report
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| {
            format!(
                "{} {}:{} {}",
                finding["kind"].as_str().unwrap(),
                finding["file"].as_str().unwrap(),
                finding["line"],
                finding["job"].as_str().unwrap_or("-")
            )
        })
        .collect()
}

/// `queues edges` has no `--config`, so each case is selected as the default.
fn edges(config: &str) -> Vec<String> {
    let copy = selected(config);
    run(copy.path(), &["queues", "edges"])
        .as_array()
        .unwrap()
        .iter()
        .map(|edge| {
            format!(
                "{} -> {}",
                edge["from"].as_str().unwrap(),
                edge["to"].as_str().unwrap()
            )
        })
        .collect()
}

/// A copy of the fixture with `config` as its default configuration.
fn selected(config: &str) -> tempfile::TempDir {
    let copy = crate::saved_fixture::materialize_path(&fixture());
    if config != ".no-mistakes.yml" {
        std::fs::copy(
            copy.path().join(config),
            copy.path().join(".no-mistakes.yml"),
        )
        .unwrap();
    }
    copy
}

const CONFIGS: [&str; 11] = [
    "unset.yml",
    "everything.yml",
    ".no-mistakes.yml",
    "enqueues-only.yml",
    "workers-only.yml",
    "enqueues-off.yml",
    "workers-off.yml",
    "both-off.yml",
    "unmatched.yml",
    "partly-unmatched.yml",
    "other-language.yml",
];

fn report(of: fn(&str) -> Vec<String>) -> String {
    CONFIGS
        .iter()
        .map(|config| format!("## {config}\n{}\n", of(config).join("\n")))
        .collect()
}

#[test]
fn queue_file_scope_check_findings() {
    assert_eq!(findings("everything.yml"), findings("unset.yml"));
    insta::assert_snapshot!("queue_file_scope_findings", report(findings));
}

#[test]
fn queue_file_scope_edges() {
    assert_eq!(edges("everything.yml"), edges("unset.yml"));
    insta::assert_snapshot!("queue_file_scope_edges", report(edges));
}

#[test]
fn queue_file_scope_commands_agree() {
    let root = fixture();
    let config = root.join(".no-mistakes.yml");
    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "queue_file_scope",
        &[("scoped", root.clone(), config)],
        &[],
        &[],
    );
    let aggregate: Vec<_> = reports["scoped"]["report"]["queues"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| json!([finding["kind"], finding["file"], finding["line"]]))
        .collect();
    assert_eq!(
        aggregate,
        [
            json!(["unmatched-producer", "api/src/send.ts", 5]),
            json!(["unmatched-worker", "jobs/src/worker.ts", 4]),
        ]
    );
    assert_eq!(findings(".no-mistakes.yml").len(), aggregate.len());

    // The producer of `refund` is in scope and its worker is not: no edge.
    let dependents = run(&root, &["dependents", "jobs/tools/processors.mts"]);
    let dependents = dependents.to_string();
    assert!(dependents.contains("jobs/tools/worker.ts"), "{dependents}");
    assert!(!dependents.contains("api/src/refund.ts"), "{dependents}");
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

/// `self-dedup-enqueue` and `queue-cycle` judge a processor, so they follow
/// `workers` also when the processor's file is outside `enqueues`.
#[test]
fn queue_file_scope_processor_checks_follow_workers() {
    let root = saved("file-scope-processor");
    for config in [".no-mistakes.yml", "enqueues-off.yml"] {
        assert_eq!(
            findings_in(&root, config),
            [
                "queue-cycle workers/invoices.ts:4 -",
                "self-dedup-enqueue workers/orders.ts:7 ship",
            ],
            "{config}"
        );
    }
}

fn planned_tests(plan: &Value) -> Vec<&str> {
    plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap())
        .collect()
}

/// A typo must not cost a test or an edge: a side with a glob that selects no
/// file narrows nothing, and every command that reads the edges names the glob.
#[test]
fn queue_globs_without_a_file_narrow_nothing_and_warn() {
    const EFFECT: &str = "Queue edges can be missing or too many until the glob is corrected.";
    const PLAN_EFFECT: &str = "Queue edges of Kafka topics and of languages other than TypeScript and JavaScript, and the tests behind them, can be missing until the glob is corrected.";
    const REMEDY: &str = "A glob selects files, not folders: write 'src/**' for all files in 'src', or [] for a side without files";
    let messages = |globs: &[&str], effect: &str| {
        globs
            .iter()
            .map(|glob| format!("queue glob '{glob}' matches no files. {REMEDY}. {effect}"))
            .collect::<Vec<_>>()
    };
    assert_eq!(edges("unmatched.yml"), edges("unset.yml"));
    assert_eq!(edges("other-language.yml"), edges("unset.yml"));
    assert_eq!(edges("partly-unmatched.yml"), edges("workers-only.yml"));

    for (config, globs) in [
        ("unset.yml", &[][..]),
        ("other-language.yml", &[]),
        (".no-mistakes.yml", &[]),
        ("unmatched.yml", &["api/scr/**", "jobs/wrokers/**"]),
        ("partly-unmatched.yml", &["api/scr/**"]),
    ] {
        let copy = selected(config);
        let root = copy.path();
        let expected = messages(globs, EFFECT);
        for command in ["edges", "related"] {
            let mut args = vec!["queues", command];
            args.extend((command == "related").then_some("jobs/src/worker.ts"));
            let (_, stderr) = run_with_stderr(root, &args);
            let warned: Vec<_> = stderr
                .lines()
                .filter(|line| line.contains("queue glob"))
                .collect();
            assert_eq!(warned.len(), expected.len(), "{config} {command}: {stderr}");
            for message in &expected {
                let line = warned.iter().any(|line| {
                    line.starts_with("warning: .no-mistakes.yml:") && line.ends_with(message)
                });
                assert!(line, "{config} {command}: {stderr}");
            }
        }
        for (command, file) in [
            ("dependents", "jobs/src/processors.mts"),
            ("dependencies", "api/src/send.ts"),
        ] {
            let (report, stderr) = run_with_stderr(root, &[command, file]);
            let details: Vec<_> = report["diagnostics"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|entry| entry["kind"] == "empty-queue-glob")
                .map(|entry| {
                    assert_eq!(entry["config"], ".no-mistakes.yml");
                    entry["detail"].as_str().unwrap()
                })
                .collect();
            assert_eq!(details, expected, "{config} {command}");
            assert_eq!(stderr.matches("queue glob").count(), expected.len());
            let imports = run(root, &[command, file, "--relationship", "import"]);
            assert!(!imports.to_string().contains("empty-queue-glob"));
        }
        let change = [
            "--full-suite-threshold=off",
            "--changed-file",
            "jobs/src/processors.mts",
        ];
        for plan in [
            run(root, &[&["tests", "plan", "vitest"][..], &change].concat()),
            run(root, &[&["tests", "plan"][..], &change].concat()),
            run(root, &["tests", "impact", "jobs/src/processors.mts"]),
        ] {
            let warned: Vec<_> = plan["warnings"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|warning| warning["type"] == "empty-queue-glob")
                .map(|warning| {
                    assert_eq!(warning["file"], ".no-mistakes.yml");
                    assert!(warning["line"].as_u64().unwrap() > 1);
                    warning["message"].as_str().unwrap()
                })
                .collect();
            assert_eq!(warned, messages(globs, PLAN_EFFECT), "{config}");
            assert_eq!(
                planned_tests(&plan),
                ["api/scripts/backfill.test.ts", "api/src/send.test.ts"],
                "{config}"
            );
        }
    }
}

/// A policy that stays on with `enqueues: []` still says what it did not judge.
/// The other notes follow the side of the file that they name.
#[test]
fn queue_file_scope_notes() {
    let root = saved("file-scope-notes");
    let notes = |config: &str| {
        let args = [
            "queues",
            "check",
            "--include-diagnostics",
            "--config",
            config,
        ];
        let report = run(&root, &args);
        let mut lines = format!("## {config}\n");
        for note in report["diagnostics"].as_array().unwrap() {
            let (file, message) = (note["file"].as_str(), note["message"].as_str());
            let place = format!("{}:{}", file.unwrap(), note["line"]);
            lines.push_str(&format!("{place} {}\n", message.unwrap()));
        }
        lines
    };
    let configs = [
        "unset.yml",
        ".no-mistakes.yml",
        "enqueues-off.yml",
        "workers-off.yml",
    ];
    insta::assert_snapshot!(configs.map(notes).join("\n"));
}

/// The finding is reported at a producer, so a producer in scope is enough to
/// say that it was not judged.
#[test]
fn queue_file_scope_keeps_the_single_flight_note_of_a_producer_in_scope() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/queue-single-flight/module-reexport-unresolved")
        .canonicalize()
        .unwrap();
    for (config, noted) in [
        (".no-mistakes.yml", true),
        ("producer-in-scope.yml", true),
        ("neither-in-scope.yml", false),
    ] {
        let (_, stderr) = run_with_stderr(&root, &["queues", "check", "--config", config]);
        let note = "single-flight-ordering was not judged for `shared/index.ts#sweep`";
        assert_eq!(stderr.contains(note), noted, "{config}: {stderr}");
    }
}

#[test]
fn celery_sites_match_imports_and_keep_call_lines() {
    let root = saved("celery");
    assert_eq!(run(&root, &["queues", "check"]), json!([]));
    let edges = run(&root, &["queues", "edges"]);
    assert!(!edges.as_array().unwrap().is_empty());
    let lines = saved("celery-lines");
    let report = json!({
        "edges": edges,
        "qualified": run(&lines, &["queues", "edges"]),
        "findings": run(&lines, &["queues", "check"]),
    });
    insta::assert_snapshot!(serde_json::to_string_pretty(&report).unwrap());
}

#[test]
fn queue_factory_caller_scope() {
    let notes = ["factory-caller-scope", "factory-caller-sides"].map(|case| {
        let report = run(&saved(case), &["queues", "check", "--include-diagnostics"]);
        assert_eq!(report["findings"], json!([]), "{case}");
        let mut lines = format!("## {case}\n");
        for note in report["diagnostics"].as_array().unwrap() {
            let file = note["file"].as_str().unwrap();
            let message = note["message"].as_str().unwrap();
            lines.push_str(&format!("{file}:{} {message}\n", note["line"]));
        }
        lines
    });
    insta::assert_snapshot!(notes.join("\n"));
}

#[test]
fn celery_star_import_matches_the_explicit_import() {
    let root = saved("celery-star");
    assert_eq!(run(&root, &["queues", "check"]), json!([]));
    let edges = run(&root, &["queues", "edges"]);
    assert!(edges.as_array().unwrap().contains(&json!({
        "from": "app/shop/star.py",
        "to": "default#shop.tasks.send_email",
        "kind": "queue-enqueue",
    })));
}

#[test]
fn symfony_unknown_handler_warns_on_stderr_by_default() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/server-queues-lang/symfony-typed-opaque-handler");
    let (findings, stderr) = run_with_stderr(&root, &["queues", "check"]);
    assert_eq!(findings, json!([]));
    assert!(stderr.contains("src/Handler/Receive.php:"), "{stderr}");
    assert!(stderr.contains("Cannot determine the Symfony Messenger handler message type. unmatched-producer cannot be judged for this queue."), "{stderr}");

    let aggregate = run(&root, &["check"]);
    assert_eq!(aggregate["queues"][0]["kind"], "unanalyzable");
    assert_eq!(aggregate["queues"][0]["file"], "src/Handler/Receive.php");
}

#[test]
fn symfony_unknown_types_preserve_kafka_jobs_and_warn_for_external_handlers() {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/server-queues-lang");
    let check = |name: &str| {
        run(
            &base.join(name),
            &["queues", "check", "--include-diagnostics"],
        )
    };
    let mixed = check("symfony-mixed-kafka");
    assert_eq!(mixed["diagnostics"].as_array().unwrap().len(), 2);
    let jobs: Vec<_> = mixed["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| json!([row["kind"], row["job"]]))
        .collect();
    assert_eq!(
        jobs,
        [
            json!(["unmatched-producer", "warehouse.out"]),
            json!(["unmatched-worker", "warehouse.in"])
        ]
    );
    let vendor = check("symfony-vendor-handlers");
    assert_eq!(vendor["findings"], json!([]));
    let lines: Vec<_> = vendor["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .map(|note| {
            assert!(note["message"]
                .as_str()
                .unwrap()
                .contains("handler message type"));
            note["line"].as_u64().unwrap()
        })
        .collect();
    assert_eq!(lines, [5, 8]);

    for case in ["symfony-missing-method", "symfony-external-handles"] {
        let known = check(case);
        assert_eq!(known["diagnostics"], json!([]), "{case}");
        assert_eq!(known["findings"][0]["job"], "App.Missing", "{case}");
    }
}

#[test]
fn commonjs_queue_planning() {
    let root = saved("commonjs-planning");
    let config = ".no-mistakes.yml";
    let edges = run(&root, &["queues", "edges", "--config", config]);
    assert_eq!(
        edges,
        json!([
            {"from":"src/jobs.js#send","to":"src/processor.js","kind":"queue-worker"},
            {"from":"src/send.js","to":"src/jobs.js#send","kind":"queue-enqueue"}
        ])
    );
    for changed in ["src/worker.js", "src/processor.js"] {
        let plan = run(
            &root,
            &[
                "tests",
                "plan",
                "vitest",
                "--config",
                config,
                "--changed-file",
                changed,
            ],
        );
        assert_eq!(plan["fallback_triggered"], false);
        assert_eq!(planned_tests(&plan), ["src/send.test.js"]);
        let impact = run(&root, &["tests", "impact", changed, "--config", config]);
        assert_eq!(planned_tests(&impact), ["src/send.test.js"]);
    }
}
#[path = "cli_queue_file_scope/dynamic_planning.rs"]
mod dynamic_planning;

use std::path::PathBuf;
use std::process::Command;

fn fixture(relative: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(relative)
        .canonicalize()
        .unwrap()
}

const REMEDY: &str = ". A glob selects files, not folders: write 'src/**' for all files in 'src', or [] for a side without files";

/// `file:line message` of each `empty-glob` finding of `queues check`, without
/// the remedy that every message ends with.
fn empty_globs(root: &std::path::Path, config: Option<&str>, filters: &[&str]) -> Vec<String> {
    let mut command = Command::new(env!("CARGO_BIN_EXE_no-mistakes"));
    command.args(["--lock-timeout", "0", "queues", "--root"]);
    command.arg(root).args(["--format", "json"]);
    for filter in filters {
        command.args(["--filter", filter]);
    }
    command.arg("check");
    if let Some(config) = config {
        command.args(["--config", config]);
    }
    let output = command.output().unwrap();
    let findings: Vec<serde_json::Value> = serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&output.stderr)));
    empty_glob_lines(&findings)
}

/// The same lines from the `queues` findings of aggregate `check`.
fn aggregate_empty_globs(root: &std::path::Path, config: Option<&str>) -> Vec<String> {
    let mut command = Command::new(env!("CARGO_BIN_EXE_no-mistakes"));
    command.args(["--lock-timeout", "0", "check", "--root"]);
    command.arg(root).args(["--format", "json"]);
    if let Some(config) = config {
        command.args(["--config", config]);
    }
    let output = command.output().unwrap();
    let report: serde_json::Value = serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&output.stderr)));
    empty_glob_lines(report["queues"].as_array().unwrap())
}

fn empty_glob_lines(findings: &[serde_json::Value]) -> Vec<String> {
    findings
        .iter()
        .filter(|finding| finding["kind"] == "empty-glob")
        .map(|finding| {
            let message = finding["message"].as_str().unwrap();
            format!(
                "{}:{} {}",
                finding["file"].as_str().unwrap(),
                finding["line"],
                message.strip_suffix(REMEDY).expect(message)
            )
        })
        .collect()
}

const NONE: [&str; 0] = [];

#[test]
fn queue_globs_match_files_of_every_language() {
    let python = fixture("test-cases/queue-ast-hop/empty-glob-python/fixture");
    assert_eq!(empty_globs(&python, None, &[]), NONE);
    for name in [
        "rails-sidekiq",
        "php-laravel",
        "php-symfony",
        "go-asynq",
        "kafka-languages",
    ] {
        let root = fixture(&format!("fixtures/lang-frontends/{name}"));
        assert_eq!(empty_globs(&root, None, &[]), NONE, "{name}");
    }
}

#[test]
fn queue_glob_typos_are_reported_in_every_config_form() {
    let python = fixture("test-cases/queue-ast-hop/empty-glob-python/fixture");
    assert_eq!(
        empty_globs(&python, Some("typo.yml"), &[]),
        ["typo.yml:7 queue glob 'jobs/taks/**/*.py' matches no files"]
    );
    let fragment = fixture("test-cases/queue-ast-hop/empty-glob-fragment/fixture");
    assert_eq!(
        empty_globs(&fragment, None, &[]),
        [".no-mistakes/projects/jobs.yml:5 queue glob 'jobs/taks/**/*.py' matches no files"]
    );
    // These configs live outside `fixtures/lang-frontends`, because the language
    // benchmark counts every file there. A config outside the root is named by
    // its full path.
    for (name, expected) in [
        (
            "go-asynq",
            "go-asynq.yml:11 queue glob 'worker/wrokers/**/*.go' matches no files",
        ),
        (
            "kafka-languages",
            "kafka-languages.yml:50 queue glob 'clusters/notifications/consmue.swift' matches no files",
        ),
    ] {
        let root = fixture(&format!("fixtures/lang-frontends/{name}"));
        let config = fixture(&format!(
            "test-cases/queue-ast-hop/empty-glob-languages/{name}.yml"
        ));
        let found = empty_globs(&root, config.to_str(), &[]);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].ends_with(expected), "{found:?}");
    }
}

#[test]
fn queue_glob_that_matches_only_ignored_files_is_reported() {
    let ignored = crate::gitignore_fixture::materialize("queue-ignored-glob");
    let git = std::process::Command::new("git")
        .args(["init", "-q"])
        .current_dir(ignored.path())
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .status()
        .unwrap();
    assert!(git.success());
    assert_eq!(
        empty_globs(ignored.path(), None, &[]),
        [".no-mistakes.yml:7 queue glob 'jobs/generated/**/*.py' matches no files"]
    );
}

#[test]
fn queue_globs_ignore_the_command_line_filter() {
    let root = fixture("test-cases/queue-ast-hop/empty-glob-typescript/fixture");
    for filter in ["jobs/src/**", "nothing/**"] {
        assert_eq!(
            empty_globs(&root, Some("fixed.yml"), &[filter]),
            NONE,
            "{filter}"
        );
        assert_eq!(
            empty_globs(&root, None, &[filter]),
            [".no-mistakes.yml:7 queue glob 'jobs/wrokers/**' matches no files"],
            "{filter}"
        );
    }
}

#[test]
fn queue_empty_globs_of_aggregate_check_match_queues_check() {
    let python = fixture("test-cases/queue-ast-hop/empty-glob-python/fixture");
    let fragment = fixture("test-cases/queue-ast-hop/empty-glob-fragment/fixture");
    let go = fixture("fixtures/lang-frontends/go-asynq");
    let go_config = fixture("test-cases/queue-ast-hop/empty-glob-languages/go-asynq.yml");
    let typescript = fixture("test-cases/queue-ast-hop/empty-glob-typescript/fixture");
    let subfolder = typescript.join("jobs");
    let outside = typescript.join(".no-mistakes.yml");
    let directory = fixture("test-cases/queue-ast-hop/empty-glob-directory/fixture");
    for (root, config) in [
        (&python, Some("typo.yml")),
        (&fragment, None),
        (&go, go_config.to_str()),
        (&subfolder, outside.to_str()),
        (&directory, Some("dir.yml")),
    ] {
        let expected = empty_globs(root, config, &[]);
        assert!(!expected.is_empty(), "{}", root.display());
        assert_eq!(
            aggregate_empty_globs(root, config),
            expected,
            "{}",
            root.display()
        );
    }
}

/// Aggregate `check` reports the `empty-glob` findings of `queues check`.
#[test]
fn queue_empty_glob_check_json_snapshot() {
    let typescript = fixture("test-cases/queue-ast-hop/empty-glob-typescript/fixture");
    let python = fixture("test-cases/queue-ast-hop/empty-glob-python/fixture");
    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "queue_empty_glob",
        &[
            (
                "typescript_typo",
                typescript.clone(),
                typescript.join(".no-mistakes.yml"),
            ),
            (
                "typescript_fixed",
                typescript.clone(),
                typescript.join("fixed.yml"),
            ),
            ("python", python.clone(), python.join(".no-mistakes.yml")),
            ("python_typo", python.clone(), python.join("typo.yml")),
        ],
        &[],
        &[],
    );
    for (case, findings) in [
        ("typescript_typo", 1),
        ("typescript_fixed", 0),
        ("python", 0),
        ("python_typo", 1),
    ] {
        let queues = reports[case]["report"]["queues"].as_array().unwrap();
        assert_eq!(queues.len(), findings, "{case}: {}", reports[case]);
        assert_eq!(reports[case]["exitCode"], i32::from(findings > 0), "{case}");
        assert!(queues.iter().all(|finding| finding["kind"] == "empty-glob"));
    }
}

/// A glob that names a folder matches no file. Alone on its side it narrows
/// nothing, so the other findings stay.
#[test]
fn queue_directory_glob_check_json_snapshot() {
    let root = fixture("test-cases/queue-ast-hop/empty-glob-directory/fixture");
    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "queue_empty_glob_directory",
        &[
            ("matching", root.clone(), root.join(".no-mistakes.yml")),
            ("directory", root.clone(), root.join("dir.yml")),
        ],
        &[],
        &[],
    );
    for (case, expected) in [
        (
            "matching",
            &["unmatched-producer", "invalid-job-id", "unmatched-worker"][..],
        ),
        (
            "directory",
            &[
                "empty-glob",
                "empty-glob",
                "unmatched-producer",
                "invalid-job-id",
                "unmatched-worker",
            ][..],
        ),
    ] {
        let kinds: Vec<_> = reports[case]["report"]["queues"]
            .as_array()
            .unwrap()
            .iter()
            .map(|finding| finding["kind"].as_str().unwrap())
            .collect();
        assert_eq!(kinds, expected, "{case}");
        assert_eq!(reports[case]["exitCode"], 1, "{case}");
    }
}

fn run(root: &std::path::Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["--lock-timeout", "0"])
        .args(args)
        .args(["--format", "json", "--root"])
        .arg(root)
        .output()
        .unwrap()
}

#[test]
fn queue_glob_that_does_not_compile_stops_the_run() {
    for (name, line, option, glob) in [
        ("typescript", 9, "workers[1]", "legacy/[*.ts"),
        ("python", 6, "enqueues[0]", "api/[*.py"),
    ] {
        let root = fixture(&format!(
            "test-cases/queue-ast-hop/invalid-glob-{name}/fixture"
        ));
        let expected = format!(
            ".no-mistakes.yml:{line}: projects.jobs.queues.{option}: contains invalid glob `{glob}`"
        );
        for args in [
            &["check"][..],
            &["queues", "check"][..],
            &["queues", "edges"][..],
        ] {
            let output = run(&root, args);
            let stderr = String::from_utf8(output.stderr).unwrap();
            assert_eq!(output.status.code(), Some(2), "{name} {args:?}: {stderr}");
            assert!(output.stdout.is_empty(), "{name} {args:?}");
            assert!(stderr.contains(&expected), "{name} {args:?}: {stderr}");
        }
        for args in [&["check"][..], &["queues", "check"][..]] {
            let args = [args, &["--config", "fixed.yml"][..]].concat();
            let output = run(&root, &args);
            let stderr = String::from_utf8(output.stderr).unwrap();
            assert_eq!(output.status.code(), Some(0), "{name} {args:?}: {stderr}");
        }
    }
}

fn run_raw(root: &std::path::Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["--lock-timeout", "0"])
        .args(args)
        .arg("--root")
        .arg(root)
        .output()
        .unwrap()
}

#[test]
fn playwright_test_glob_that_does_not_compile_stops_every_reader() {
    for (name, line, option, glob, fixed_code) in [
        ("include", 5, "testInclude[0]", "src/[mail.ts", 0),
        ("exclude", 6, "testExclude[0]", "src/[mail.ts", 1),
    ] {
        let root = fixture(&format!(
            "test-cases/queue-ast-hop/invalid-playwright-test-{name}/fixture"
        ));
        let expected = format!(
            ".no-mistakes.yml:{line}: tests.playwright.{option}: contains invalid glob `{glob}`"
        );
        let mut first_stderr = None;
        for args in [
            &["check", "--format", "json"][..],
            &["check", "--config", ".no-mistakes.yml", "--format", "json"][..],
            &["queues", "check", "--format", "json"][..],
            &[
                "queues",
                "check",
                "--config",
                ".no-mistakes.yml",
                "--format",
                "json",
            ][..],
            &["queues", "edges", "--format", "json"][..],
            &["queues", "related", "src/mail.ts", "--format", "json"][..],
            &["playwright", "check", "--json"][..],
            &[
                "playwright",
                "check",
                "--config",
                ".no-mistakes.yml",
                "--json",
            ][..],
            &[
                "tests",
                "plan",
                "playwright",
                "--changed-file",
                "src/mail.ts",
                "--format",
                "json",
            ][..],
            &[
                "tests",
                "plan",
                "playwright",
                "--changed-file",
                "src/mail.ts",
                "--config",
                ".no-mistakes.yml",
                "--format",
                "json",
            ][..],
            &["data-pw", "welcome", "--format", "json"][..],
        ] {
            let output = run_raw(&root, args);
            let stderr = String::from_utf8(output.stderr).unwrap();
            assert_eq!(output.status.code(), Some(2), "{name} {args:?}: {stderr}");
            assert!(output.stdout.is_empty(), "{name} {args:?}");
            assert_eq!(
                stderr.matches(&expected).count(),
                1,
                "{name} {args:?}: {stderr}"
            );
            assert_eq!(stderr.lines().count(), 1, "{name} {args:?}: {stderr}");
            match &first_stderr {
                Some(first) => assert_eq!(&stderr, first, "{name} {args:?}"),
                None => first_stderr = Some(stderr),
            }
        }
        let fixed = run(&root, &["queues", "check", "--config", "fixed.yml"]);
        let stderr = String::from_utf8(fixed.stderr).unwrap();
        assert_eq!(fixed.status.code(), Some(fixed_code), "{name}: {stderr}");
        let findings: serde_json::Value = serde_json::from_slice(&fixed.stdout).unwrap();
        if fixed_code == 0 {
            assert_eq!(findings, serde_json::json!([]), "{name}");
        } else {
            let kinds: Vec<_> = findings
                .as_array()
                .unwrap()
                .iter()
                .map(|finding| (finding["kind"].as_str().unwrap(), finding["line"].as_u64()))
                .collect();
            assert_eq!(
                kinds,
                vec![
                    ("missing-job-option", Some(3)),
                    ("unmatched-producer", Some(3))
                ],
                "{name}: {findings}"
            );
        }
    }
}

#[test]
fn typescript_positional_send_does_not_report_unmatched_kafka_producer() {
    let root = fixture("test-cases/queue-ast-hop/kafka-ts-send-string/fixture");
    let check_output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["--lock-timeout", "0", "queues", "--root"])
        .arg(&root)
        .args(["--format", "json", "check"])
        .output()
        .unwrap();
    assert!(
        check_output.status.success(),
        "{}",
        String::from_utf8_lossy(&check_output.stderr)
    );
    let findings: serde_json::Value = serde_json::from_slice(&check_output.stdout).unwrap();
    assert_eq!(findings, serde_json::json!([]));

    let edges_output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["--lock-timeout", "0", "queues", "--root"])
        .arg(&root)
        .args(["--format", "json", "edges"])
        .output()
        .unwrap();
    assert!(
        edges_output.status.success(),
        "{}",
        String::from_utf8_lossy(&edges_output.stderr)
    );
    let edges: Vec<serde_json::Value> = serde_json::from_slice(&edges_output.stdout).unwrap();
    let mut pairs: Vec<_> = edges
        .iter()
        .map(|edge| {
            (
                edge["kind"].as_str().unwrap(),
                edge["from"].as_str().unwrap(),
                edge["to"].as_str().unwrap(),
            )
        })
        .collect();
    pairs.sort_unstable();
    assert_eq!(
        pairs,
        vec![
            (
                "queue-enqueue",
                "src/api/kafkajs-producer.ts",
                "default#order.kafkajs"
            ),
            ("queue-enqueue", "src/api/mixed.ts", "default#order.mixed"),
            (
                "queue-enqueue",
                "src/api/orders-ctor.ts",
                "default#order.nest"
            ),
            (
                "queue-enqueue",
                "src/api/orders-inject.ts",
                "default#order.injected"
            ),
            (
                "queue-worker",
                "default#order.injected",
                "src/work/consumer.ts"
            ),
            (
                "queue-worker",
                "default#order.kafkajs",
                "src/work/consumer.ts"
            ),
            (
                "queue-worker",
                "default#order.mixed",
                "src/work/consumer.ts"
            ),
            ("queue-worker", "default#order.nest", "src/work/consumer.ts"),
        ]
    );
}

use std::path::PathBuf;
use std::process::Command;

fn fixture(relative: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(relative)
        .canonicalize()
        .unwrap()
}

/// `file:line message` of each `empty-glob` finding of `queues check`.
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
    findings
        .iter()
        .filter(|finding| finding["kind"] == "empty-glob")
        .map(|finding| {
            format!(
                "{}:{} {}",
                finding["file"].as_str().unwrap(),
                finding["line"],
                finding["message"].as_str().unwrap()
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

/// Aggregate `check` leaves `empty-glob` to `queues check`.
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
    for case in [
        "typescript_typo",
        "typescript_fixed",
        "python",
        "python_typo",
    ] {
        assert_eq!(reports[case]["exitCode"], 0, "{case}: {}", reports[case]);
        assert_eq!(reports[case]["report"]["queues"], serde_json::json!([]));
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

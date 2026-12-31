// no-mistakes-disable-file test-correspondence: child include slice of the parent CLI subprocess test
#[test]
fn vitest_working_directory_commands() {
    let root = crate::common::fixture("vitest-working-directory");
    let plan = |config: &str| {
        run(&[
            "tests",
            "plan",
            "vitest",
            "--full-suite-threshold=off",
            "--root",
            root.to_str().unwrap(),
            "--config",
            root.join(config).to_str().unwrap(),
            "--changed-file",
            "pkg/src/count.ts",
            "--format",
            "commands",
        ])
    };
    for (config, command) in [
        // From the repository root, test.dir "./src" cannot see pkg/src.
        ("before.yml", ""),
        (
            "root.yml",
            "vitest --config pkg/root.config.ts pkg/src/count.test.ts",
        ),
        (
            ".no-mistakes.yml",
            "(cd ./pkg && vitest --config vite.config.ts src/count.test.ts)",
        ),
    ] {
        let output = plan(config);
        assert!(output.status.success(), "{output:?}");
        assert_eq!(stdout(&output).trim(), command);
    }
    for config in ["invalid-missing.yml", "outside.yml"] {
        let output = plan(config);
        assert!(!output.status.success());
        let message = String::from_utf8_lossy(&output.stderr);
        assert!(
            message.contains("tests.vitest.workingDirectories")
                && message.contains("root-relative directory"),
            "{message}"
        );
    }
}

#[test]
fn vitest_working_directory_config_spellings() {
    let root = crate::common::fixture("vitest-working-directory");
    for config in ["dot.yml", "policy.yml", "glob.yml"] {
        let config_path = root.join(config);
        let common = [
            "--root",
            root.to_str().unwrap(),
            "--config",
            config_path.to_str().unwrap(),
            "--format",
            "commands",
        ];
        for mut args in [
            vec!["tests", "targets", "vitest", "pkg/src/count.test.ts"],
            vec![
                "tests",
                "plan",
                "vitest",
                "--full-suite-threshold=off",
                "--changed-file",
                "pkg/src/count.test.ts",
            ],
        ] {
            args.extend(common);
            let output = run(&args);
            if config == "glob.yml" {
                assert!(!output.status.success());
                assert!(
                    String::from_utf8_lossy(&output.stderr).contains("explicit config path"),
                    "{output:?}"
                );
            } else {
                assert!(output.status.success(), "{output:?}");
                let command = stdout(&output);
                assert!(!command.is_empty());
                for line in command.lines() {
                    assert!(
                        line.starts_with("(cd ./pkg && vitest --config vite.config.ts "),
                        "{command}"
                    );
                    assert!(line.ends_with("src/count.test.ts)"), "{command}");
                }
                if config == "policy.yml" {
                    assert!(command.contains("--project unit"), "{command}");
                }
            }
        }
    }
}

#[test]
fn vitest_working_directory_impacted_checks_match_plan() {
    let root = crate::common::fixture("vitest-twin-directories");
    let common = [
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        "one/src/count.test.ts",
        "--changed-file",
        "two/src/count.test.ts",
    ];
    let mut args = vec![
        "tests",
        "plan",
        "vitest",
        "--full-suite-threshold=off",
        "--format",
        "commands",
    ];
    args.extend(common);
    let plan = run(&args);
    assert!(plan.status.success(), "{plan:?}");
    let expected = "(cd ./one && vitest --config vite.config.ts src/count.test.ts)\n(cd ./two && vitest --config vite.config.ts src/count.test.ts)";
    assert_eq!(stdout(&plan).trim(), expected);
    for format in ["paths", "human", "md"] {
        let mut args = vec!["impacted-checks", "--format", format];
        args.extend(common);
        let checks = run(&args);
        assert!(checks.status.success(), "{checks:?}");
        let rendered = stdout(&checks);
        let commands = rendered
            .lines()
            .filter(|line| line.contains("vitest --config"))
            .map(|line| line.trim_start_matches("- "))
            .collect::<Vec<_>>();
        assert_eq!(commands.join("\n"), expected, "{rendered}");
    }
}

#[test]
fn vitest_mapped_discovery_agrees_across_commands() {
    let root = crate::common::fixture("vitest-mapped-discovery");
    let root = root.to_str().unwrap();
    let file = "pkg/src/count.test.ts";
    let expected = "(cd ./pkg && vitest --config ../vite.config.ts src/count.test.ts)";
    for args in [
        &[
            "tests",
            "plan",
            "vitest",
            "--full-suite-threshold=off",
            "--changed-file",
            file,
            "--format",
            "commands",
        ][..],
        &["tests", "targets", "vitest", file, "--format", "commands"],
        &[
            "impacted-checks",
            "--changed-file",
            file,
            "--format",
            "paths",
        ],
    ] {
        let output = run(&[args, &["--root", root]].concat());
        assert!(output.status.success(), "{output:?}");
        assert_eq!(stdout(&output).trim(), expected, "{args:?}");
    }
}

#[test]
fn vitest_mapped_discovery_scopes_roots_and_exclusions() {
    let root = crate::common::fixture("vitest-mapped-discovery");
    for (config, expected) in [
        (".no-mistakes.yml", "pkg/src/count.test.ts"),
        ("relative.yml", "pkg/sub/src/count.test.ts"),
        ("absolute.yml", "sub/src/count.test.ts"),
        ("unmapped.yml", "sub/src/count.test.ts"),
        (
            "workspace.yml",
            "pkg/src/count.test.ts\npkg/sub/src/count.test.ts",
        ),
    ] {
        let output = run(&[
            "tests",
            "plan",
            "vitest",
            "--full-suite-threshold=off",
            "--root",
            root.to_str().unwrap(),
            "--config",
            root.join(config).to_str().unwrap(),
            "--changed-file",
            "src/count.test.ts",
            "--changed-file",
            "sub/src/count.test.ts",
            "--changed-file",
            "pkg/src/count.test.ts",
            "--changed-file",
            "pkg/src/skip.test.ts",
            "--changed-file",
            "pkg/sub/src/count.test.ts",
            "--format",
            "paths",
        ]);
        assert!(output.status.success(), "{output:?}");
        assert_eq!(stdout(&output).trim(), expected, "{config}");
    }
}

#[test]
fn vitest_string_cwd_selects_package_projects() {
    let root = crate::common::fixture("vitest-string-cwd");
    let both = "pkg/apps/a/count.test.ts\npkg/sub/count.test.ts";
    for (config, expected) in [
        ("ts.yml", both),
        ("js.yml", both),
        ("json.yml", both),
        ("rooted.yml", "pkg/apps/a/count.test.ts"),
        ("local.yml", "pkg/apps/a/count.test.ts"),
        ("brace.yml", "pkg/sub/count.test.ts"),
    ] {
        let output = run(&[
            "tests",
            "plan",
            "vitest",
            "--root",
            root.to_str().unwrap(),
            "--config",
            root.join(config).to_str().unwrap(),
            "--full-suite-threshold=off",
            "--format",
            "paths",
            "--changed-file",
            "sub/count.test.ts",
            "--changed-file",
            "apps/a/count.test.ts",
            "--changed-file",
            "pkg/sub/count.test.ts",
            "--changed-file",
            "pkg/apps/a/count.test.ts",
            "--changed-file",
            "pkg/apps/skip/count.test.ts",
        ]);
        assert!(output.status.success(), "{output:?}");
        assert_eq!(stdout(&output).trim(), expected, "{config}");
    }
}

#[test]
fn vitest_string_cwd_root_check_matches_implicit_root() {
    let root = crate::common::fixture("vitest-string-cwd");
    let output = run(&[
        "impacted-checks",
        "--root",
        root.to_str().unwrap(),
        "--config",
        root.join("root.yml").to_str().unwrap(),
        "--changed-file",
        "sub/count.test.ts",
        "--format",
        "json",
    ]);
    assert!(output.status.success(), "{output:?}");
    let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    let checks = report["checks"].as_array().unwrap();
    assert_eq!(checks.len(), 1, "{report}");
    assert_eq!(checks[0]["cwd"], ".");
    assert_eq!(checks[0]["kind"], "test");
}

#[path = "../vitest_root_precedence.rs"]
mod vitest_root_precedence;

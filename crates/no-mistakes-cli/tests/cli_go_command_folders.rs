use crate::common::{fixture, run, stdout};

fn commands(name: &str, config: &str, changed: &[&str]) -> Vec<String> {
    let root = fixture(name);
    let mut args = vec![
        "tests",
        "plan",
        "go",
        "--full-suite-threshold=off",
        "--root",
        root.to_str().unwrap(),
    ];
    args.extend(["--config", config, "--format", "commands"]);
    for file in changed {
        args.extend(["--changed-file", file]);
    }
    let output = run(&args);
    assert!(output.status.success(), "{output:?}");
    stdout(&output).lines().map(str::to_owned).collect()
}

#[test]
fn go_commands_name_the_folder_of_the_module() {
    for (changed, expected) in [
        (vec!["clock/clock.go"], vec!["go test ./clock"]),
        (vec!["shop/cart/cart.go"], vec!["go -C shop test ./cart"]),
        (
            vec!["extra/size/size_test.go"],
            vec!["go -C extra test ./size"],
        ),
        (
            vec!["libs/words/words.go"],
            vec!["go -C libs/words test ./."],
        ),
        (
            vec!["shop/cart/cart.go", "tools/cart/cart.go"],
            vec!["go -C shop test ./cart", "go -C tools test ./cart"],
        ),
    ] {
        assert_eq!(
            commands("go-command-folders", ".no-mistakes.yml", &changed),
            expected,
            "{changed:?}"
        );
    }
}

#[test]
fn go_work_commands_name_the_package_from_the_root() {
    // `default.yml` does not ask for the workspace, but Go uses it all the same.
    for config in [".no-mistakes.yml", "default.yml"] {
        assert_eq!(
            commands("go-context", config, &["app/ink/pen.go"]),
            ["go test ./app/ink"],
            "{config}"
        );
    }
}

#[test]
fn impacted_checks_give_go_commands_that_run_from_the_root() {
    let root = fixture("go-command-folders");
    let files = ["clock/clock.go", "shop/cart/cart.go", "tools/cart/cart.go"];
    let mut args = vec!["impacted-checks"];
    args.extend(files);
    args.extend(["--root", root.to_str().unwrap(), "--format", "json"]);
    let output = run(&args);
    assert!(output.status.success(), "{output:?}");
    let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    let mut found: Vec<_> = report["checks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|check| (check["command"].to_string(), check["files"].to_string()))
        .collect();
    found.sort();
    assert_eq!(
        found,
        [
            (
                r#"["go","-C","shop","test","./cart"]"#,
                r#"["shop/cart/cart_test.go"]"#
            ),
            (
                r#"["go","-C","tools","test","./cart"]"#,
                r#"["tools/cart/cart_test.go"]"#
            ),
            (r#"["go","test","./clock"]"#, r#"["clock/clock_test.go"]"#),
        ]
        .map(|(command, files)| (command.to_owned(), files.to_owned()))
    );
}

#[test]
fn a_module_that_go_work_leaves_out_gets_a_plan_warning() {
    let root = fixture("go-work-gap");
    let root = root.to_str().unwrap();
    let warnings = |args: &[&str]| -> serde_json::Value {
        let output = run(&[args, &["--root", root, "--format", "json"]].concat());
        assert!(output.status.success(), "{output:?}");
        let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
        report["warnings"].clone()
    };
    let plan = ["tests", "plan", "go", "--changed-file"];
    let expected = serde_json::json!([{
        "type": "go-module-not-in-go-work",
        "message": "the root `go.work` does not list the module `unused`, so Go refuses the \
                    test command of its packages; add a `use` entry for it, or set `GOWORK=off` \
                    when you run the command",
        "file": "go.work",
    }]);
    let nothing = serde_json::json!([]);
    // Only for a test that the plan selects.
    assert_eq!(
        warnings(&[&plan[..], &["app/cart/cart.go"]].concat()),
        nothing
    );
    assert_eq!(
        warnings(&[&plan[..], &["unused/price/price.go"]].concat()),
        expected
    );
    assert_eq!(warnings(&["impacted-checks", "app/cart/cart.go"]), nothing);
    assert_eq!(
        warnings(&["impacted-checks", "unused/price/price.go"]),
        expected
    );
}

#[test]
fn go_work_counts_without_a_config_file() {
    let root = fixture("go-work-no-config");
    let root = root.to_str().unwrap();
    for (test, command, warned) in [
        ("app/cart/cart_test.go", "go test ./app/cart", false),
        (
            "unused/price/price_test.go",
            "go -C unused test ./price",
            true,
        ),
    ] {
        let args = ["tests", "plan", "go", "--root", root, "--changed-file"];
        let output = run(&[&args[..], &[test, "--format", "commands"]].concat());
        assert!(output.status.success(), "{output:?}");
        assert_eq!(stdout(&output).trim(), command);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(
            stderr.contains("does not list the module"),
            warned,
            "{stderr}"
        );
    }
}

#[test]
fn a_go_work_that_cannot_be_parsed_gets_a_plan_warning() {
    let root = fixture("go-work-invalid");
    let root = root.to_str().unwrap();
    let args = [
        "tests",
        "plan",
        "go",
        "--full-suite-threshold=off",
        "--root",
        root,
        "--changed-file",
    ];
    let output = run(&[
        &args[..],
        &["app/cart/cart_test.go", "--format", "commands"],
    ]
    .concat());
    assert!(output.status.success(), "{output:?}");
    assert_eq!(stdout(&output).trim(), "go -C app test ./cart");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("warning: go.work: the root `go.work` cannot be read (invalid go.work"),
        "{stderr}"
    );
}

#[test]
fn plain_commands_print_the_go_work_warning_on_stderr() {
    let root = fixture("go-work-gap");
    let root = root.to_str().unwrap();
    let changed = "unused/price/price.go";
    for (args, format) in [
        (
            &["tests", "plan", "go", "--changed-file", changed][..],
            "commands",
        ),
        (&["impacted-checks", changed], "paths"),
    ] {
        let output = run(&[args, &["--root", root, "--format", format]].concat());
        assert!(output.status.success(), "{output:?}");
        assert_eq!(stdout(&output).trim(), "go -C unused test ./price");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains("warning: go.work: the root `go.work` does not list the module"),
            "{stderr}"
        );
    }
}

#[test]
fn test_targets_name_the_folder_of_the_module() {
    let root = fixture("go-command-folders");
    let output = run(&[
        "tests",
        "targets",
        "go",
        "shop/cart/cart_test.go",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "commands",
    ]);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(stdout(&output).trim(), "go -C shop test ./cart");
}

#[test]
fn test_targets_warn_without_failing_on_go_work_gap() {
    let root = fixture("go-work-gap");
    let output = run(&[
        "tests",
        "targets",
        "go",
        "unused/price/price_test.go",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "commands",
    ]);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(stdout(&output).trim(), "go -C unused test ./price");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("warning: go.work: the root `go.work` does not list the module `unused`"),
        "{stderr}"
    );
}

#[test]
fn test_targets_deduplicate_repeated_go_work_warnings() {
    let root = fixture("go-work-gap");
    let root = root.to_str().unwrap();
    let base = [
        "tests",
        "targets",
        "go",
        "unused/price/price_test.go",
        "unused/tax/tax_test.go",
        "--root",
        root,
    ];
    let json_output = run(&[&base[..], &["--format", "json"]].concat());
    assert!(json_output.status.success(), "{json_output:?}");
    let report: serde_json::Value = serde_json::from_str(&stdout(&json_output)).unwrap();
    let warnings = report["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 1, "{report}");
    assert_eq!(warnings[0]["type"], "go-module-not-in-go-work");
    assert_eq!(warnings[0]["file"], "go.work");

    let cmd_output = run(&[&base[..], &["--format", "commands"]].concat());
    assert!(cmd_output.status.success(), "{cmd_output:?}");
    let lines: Vec<_> = stdout(&cmd_output).lines().map(str::to_owned).collect();
    assert_eq!(
        lines,
        ["go -C unused test ./price", "go -C unused test ./tax"]
    );
    let stderr = String::from_utf8_lossy(&cmd_output.stderr);
    assert_eq!(stderr.matches("warning: go.work:").count(), 1, "{stderr}");
}

#[test]
fn test_targets_warn_without_failing_on_invalid_go_work() {
    let root = fixture("go-work-invalid");
    let output = run(&[
        "tests",
        "targets",
        "go",
        "app/cart/cart_test.go",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "commands",
    ]);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(stdout(&output).trim(), "go -C app test ./cart");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("warning: go.work: the root `go.work` cannot be read (invalid go.work"),
        "{stderr}"
    );
}

#[test]
fn late_go_selections_keep_one_workspace_warning() {
    let root = fixture("go-work-gap");
    for extra in [
        &["--changes", "incomplete.json"][..],
        &[
            "go",
            "--config",
            "fallback.yml",
            "--environment",
            "ci",
            "--changed-file",
            "fallback.yml",
        ],
    ] {
        let mut args = vec![
            "tests",
            "plan",
            "--root",
            root.to_str().unwrap(),
            "--format",
            "json",
            "--full-suite-threshold=off",
        ];
        args.extend_from_slice(extra);
        let output = run(&args);
        assert!(output.status.success(), "{output:?}");
        let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
        let warnings = plan["warnings"].as_array().unwrap();
        assert_eq!(
            warnings
                .iter()
                .filter(|w| w["type"] == "go-module-not-in-go-work")
                .count(),
            1,
            "{plan}"
        );
    }
}

#[test]
fn unconfigured_nested_go_module_stays_outside_parent_fallback() {
    let root = fixture("go-nested-module");
    let root = root.to_str().unwrap();
    let plan = |changed: &str| -> serde_json::Value {
        let output = run(&[
            "tests",
            "plan",
            "go",
            "--full-suite-threshold=off",
            "--root",
            root,
            "--changed-file",
            changed,
            "--format",
            "json",
        ]);
        assert!(output.status.success(), "{output:?}");
        serde_json::from_str(&stdout(&output)).unwrap()
    };
    let selected = |report: &serde_json::Value| -> Vec<String> {
        report["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["test_file"].as_str().unwrap().to_owned())
            .collect()
    };

    let nested_src = plan("sdk/sub/sub.go");
    assert_eq!(selected(&nested_src), Vec::<String>::new(), "{nested_src}");
    assert_eq!(nested_src["fallback_triggered"], false, "{nested_src}");
    assert!(
        nested_src["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["type"] == "unconfigured-language"),
        "{nested_src}"
    );
    assert!(
        nested_src["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .all(|w| w["type"] != "go-module-not-in-go-work"),
        "{nested_src}"
    );

    let nested_mod = plan("sdk/go.mod");
    assert_eq!(selected(&nested_mod), Vec::<String>::new(), "{nested_mod}");
    assert_eq!(nested_mod["fallback_triggered"], false, "{nested_mod}");

    let root_mod = plan("go.mod");
    assert_eq!(
        selected(&root_mod),
        vec!["pkg/core/core_test.go", "pkg/util/util_test.go"],
        "{root_mod}"
    );
    assert_eq!(root_mod["fallback_triggered"], true, "{root_mod}");
    assert_eq!(root_mod["warnings"], serde_json::json!([]), "{root_mod}");

    let nested_test = plan("sdk/sub/sub_test.go");
    assert_eq!(
        selected(&nested_test),
        vec!["sdk/sub/sub_test.go"],
        "{nested_test}"
    );
    assert_eq!(
        nested_test["selected_tests"][0]["targets"][0]["base_command"],
        serde_json::json!(["go", "-C", "sdk", "test"]),
        "{nested_test}"
    );
    assert!(
        nested_test["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["type"] == "go-module-not-in-go-work"),
        "{nested_test}"
    );
}

#[test]
fn go_execution_targets_and_impacted_checks_preserve_and_batch_packages() {
    let root = fixture("go-batched-checks");
    let root = root.to_str().unwrap();

    let plan_output = run(&[
        "tests",
        "plan",
        "go",
        "--full-suite-threshold=off",
        "--root",
        root,
        "--changed-file",
        "pkg/shared/shared.go",
        "--format",
        "json",
    ]);
    assert!(plan_output.status.success(), "{plan_output:?}");
    let plan: serde_json::Value = serde_json::from_str(&stdout(&plan_output)).unwrap();
    let targets: Vec<_> = plan["execution_targets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|target| {
            (
                target["base_command"].clone(),
                target["runner_args"].clone(),
                target["test_files"].clone(),
            )
        })
        .collect();
    assert_eq!(
        targets,
        vec![
            (
                serde_json::json!(["go", "test"]),
                serde_json::json!(["./pkg/alpha"]),
                serde_json::json!(["pkg/alpha/alpha_test.go"]),
            ),
            (
                serde_json::json!(["go", "test"]),
                serde_json::json!(["./pkg/beta"]),
                serde_json::json!(["pkg/beta/beta_test.go"]),
            ),
        ],
        "{plan}"
    );

    let checks_output = run(&[
        "impacted-checks",
        "service/core/core.go",
        "--root",
        root,
        "--format",
        "json",
    ]);
    assert!(checks_output.status.success(), "{checks_output:?}");
    let report: serde_json::Value = serde_json::from_str(&stdout(&checks_output)).unwrap();
    let checks = report["checks"].as_array().unwrap();
    assert_eq!(checks.len(), 1, "{report}");
    assert_eq!(
        checks[0]["command"],
        serde_json::json!(["go", "-C", "service", "test", "./one", "./two"])
    );
    assert_eq!(
        checks[0]["files"],
        serde_json::json!(["service/one/one_test.go", "service/two/two_test.go"])
    );
}

#[path = "symfony.rs"]
mod symfony;

use super::{fixture, paths, query, Value, DEFAULT};

#[test]
fn php_use_requires_a_matching_full_class_name() {
    let root = fixture("issue-9925");
    for file in [
        "src/Utils/LegacyTimer.php",
        "src/Utils/ModernTimer.php",
        "src/Utils/Polyfill.php",
    ] {
        let files = paths(&root, DEFAULT, "dependents", file);
        assert!(
            files.iter().any(|path| path == "src/Other/TimeSource.php"),
            "{files:?}"
        );
        assert!(
            files.iter().any(|path| path == "shared/TimerConsumer.php"),
            "{files:?}"
        );
        let args = [
            "tests",
            "plan", "php",
            "--full-suite-threshold=off",
            "--format",
            "paths",
            "--changed-file",
            file,
        ];
        let tests = query(&root, DEFAULT, &args);
        assert!(
            tests.lines().any(|path| path == "tests/TimerTest.php"),
            "{tests}"
        );
    }
    let file = "src/Utils/DateTime.php";
    let args = [
        "tests",
        "plan", "php",
        "--full-suite-threshold=off",
        "--format",
        "paths",
        "--changed-file",
        file,
    ];
    assert_eq!(
        query(&root, DEFAULT, &args).trim(),
        "tests/LocalClockTest.php"
    );
    assert!(
        paths(&root, DEFAULT, "dependents", "src/Utils/Conditional.php")
            .contains(&"src/Other/LocalClock.php".into())
    );
    assert!(
        paths(&root, DEFAULT, "dependents", "src/Other/Timestamped.php")
            .contains(&"src/Other/Event.php".into())
    );
    assert_eq!(
        paths(&root, DEFAULT, "dependents", file),
        [
            "composer.json",
            "shared/Calendar.php",
            "src/Other/LocalClock.php",
            "tests/LocalClockTest.php"
        ]
    );
}

#[test]
fn php_references_follow_namespace_and_aliases() {
    let root = fixture("issue-9924");
    let feeds = "src/Feeds";
    for name in [
        "Contract", "Helper", "Failure", "Input", "Output", "Check", "Factory",
    ] {
        let file = format!("{feeds}/{name}.php");
        let output = query(&root, DEFAULT, &["dependents", &file, "--format", "json"]);
        let result: Value = serde_json::from_str(&output).unwrap();
        assert!(
            result["files"]
                .as_array()
                .unwrap()
                .iter()
                .any(|row| row["path"] == "src/Feeds/Consumer.php"
                    && row["via"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|kind| kind == "php-ref")),
            "{file}: {result}"
        );
    }
    assert_eq!(
        paths(&root, DEFAULT, "dependents", "src/Feeds/BaseFeed.php"),
        ["composer.json", "src/Feeds/OrderFeed.php"]
    );
    assert_eq!(
        paths(&root, DEFAULT, "dependents", "src/Feeds/OrderMap.php"),
        [
            "composer.json",
            "src/Feeds/OrderFeed.php",
            "src/Other/Partial.php",
            "src/Other/Report.php"
        ]
    );
}

#[test]
fn changed_php_helper_selects_the_test_that_uses_it() {
    let root = fixture("php-test-helpers");
    let changed = "tests/Support/CartFactory.php";
    let args = ["tests", "plan", "php", "--full-suite-threshold=off", "--format", "paths"];
    let output = query(
        &root,
        DEFAULT,
        &[&args[..], &["--changed-file", changed]].concat(),
    );
    assert_eq!(
        output.lines().collect::<Vec<_>>(),
        [changed, "tests/Unit/CartTest.php"]
    );
}

#[test]
fn php_call_sites_follow_resolved_names() {
    for (case, file, symbol, expected) in [
        (
            "issue-9925",
            "src/Utils/DateTime.php",
            "DateTime",
            vec!["shared/Calendar.php", "src/Other/LocalClock.php"],
        ),
        (
            "issue-9924",
            "src/Feeds/OrderMap.php",
            "App.Feeds.OrderMap",
            vec![
                "src/Feeds/OrderFeed.php",
                "src/Other/Partial.php",
                "src/Other/Report.php",
            ],
        ),
    ] {
        let args = ["call-sites", file, symbol, "--format", "json"];
        let output = query(&fixture(case), DEFAULT, &args);
        let result: Value = serde_json::from_str(&output).unwrap();
        let callers: Vec<_> = result["callSites"]
            .as_array()
            .unwrap()
            .iter()
            .map(|site| site["file"].as_str().unwrap())
            .collect();
        assert_eq!(callers, expected, "{output}");
    }
}

#[test]
fn symfony_service_dependencies_and_test_reachability() {
    let root = fixture("issue-9929");
    let services = "config/services.yaml";
    assert_eq!(
        paths(&root, DEFAULT, "dependencies", services),
        [
            "config/extra.yml",
            "src/ById.php",
            "src/Env.php",
            "src/Feeds/Auto.php",
            "src/Imported.php",
            "src/Order.php"
        ]
    );
    assert!(paths(&root, DEFAULT, "dependents", "src/Order.php").contains(&services.to_owned()));
    for (changed, expected) in [
        (
            services,
            vec![
                "tests/AutoTest.php",
                "tests/ByIdTest.php",
                "tests/EnvTest.php",
                "tests/ImportedTest.php",
                "tests/OrderTest.php",
            ],
        ),
        ("config/extra.yml", vec!["tests/ImportedTest.php"]),
        ("config/services_test.yaml", vec!["tests/OverrideTest.php"]),
        ("src/Order.php", vec!["tests/OrderTest.php"]),
    ] {
        let output = query(
            &root,
            DEFAULT,
            &[
                "tests",
                "plan", "php",
                "--full-suite-threshold=off",
                "--changed-file",
                changed,
                "--format",
                "json",
            ],
        );
        let plan: Value = serde_json::from_str(&output).unwrap();
        assert_eq!(super::selected(&plan), expected, "{plan}");
        assert_eq!(plan["fallback_triggered"], false);
        let warnings = plan["warnings"].as_array().unwrap();
        assert_eq!(warnings.len(), 1, "{plan}");
        assert_eq!(warnings[0]["file"], services);
        assert!(warnings[0]["message"]
            .as_str()
            .unwrap()
            .contains("%implementation%"));
    }
    assert!(paths(&root, DEFAULT, "dependencies", "config/unrelated.yaml").is_empty());
    for config in ["laravel.yml", "plain.yml"] {
        assert!(paths(&root, config, "dependencies", services).is_empty());
    }
}

#[test]
fn symfony_dynamic_resource_reports_the_service_file() {
    let file = "broken/config/services.yaml";
    let output = query(
        &fixture("issue-9929"),
        "broken.yml",
        &["dependencies", file, "--format", "json"],
    );
    let result: Value = serde_json::from_str(&output).unwrap();
    assert_eq!(result["diagnostics"][0]["file"], file);
    assert!(result["diagnostics"][0]["detail"]
        .as_str()
        .unwrap()
        .contains("unsupported resource"));
    assert_eq!(result["files"], serde_json::json!([]));
}

// Run in place so the literal brackets in the project path reach the matcher.
fn service_plan(app: &str, file: &str) -> Value {
    let root = fixture("issue-9929-review").join(app);
    let output = super::run(&[
        "tests",
        "plan", "php",
        "--full-suite-threshold=off",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        file,
        "--format",
        "json",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn symfony_partial_lists_keep_later_imports_and_classes() {
    let services = service_plan("partial", "config/services.yaml");
    assert_eq!(
        super::selected(&services),
        ["tests/MailerTest.php", "tests/OrderTest.php"]
    );
    let root = fixture("issue-9929-review").join("partial");
    let direct = query(
        &root,
        DEFAULT,
        &[
            "dependencies",
            "config/services.yaml",
            "--depth",
            "1",
            "--format",
            "paths",
        ],
    );
    assert_eq!(
        direct.lines().collect::<Vec<_>>(),
        ["config/directory.yml", "config/extra.yml", "src/Order.php"]
    );
    let warnings = services["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 2, "{services}");
    for (file, reason) in [
        ("config/services.yaml", "parameters.php"),
        ("config/directory.yml", "app.bad"),
    ] {
        let warning = warnings
            .iter()
            .find(|warning| warning["file"] == file)
            .unwrap();
        let message = warning["message"].as_str().unwrap();
        assert!(message.contains(reason), "{message}");
        assert!(message.contains("PSR-4"), "{message}");
        assert!(!message.contains("encoding or permissions"), "{message}");
    }
    let directory = service_plan("partial", "config/directory.yml");
    assert_eq!(
        super::selected(&directory),
        ["tests/MailerTest.php", "tests/OrderTest.php"]
    );
    assert_eq!(directory["fallback_triggered"], false);
}

#[test]
fn symfony_empty_sections_null_options_arguments_and_literal_checkout_path() {
    for (file, expected) in [
        ("config/empty.yml", vec![]),
        ("config/arguments.yml", vec!["tests/MailerTest.php"]),
        ("config/flags.yml", vec!["tests/OrderTest.php"]),
        ("config/glob.yml", vec!["tests/OrderTest.php"]),
        (
            "config/services_test.yaml",
            vec!["tests/MailerTest.php", "tests/OrderTest.php"],
        ),
        (
            "config/services.yaml",
            vec!["tests/MailerTest.php", "tests/OrderTest.php"],
        ),
    ] {
        let plan = service_plan("valid[1]", file);
        assert_eq!(plan["warnings"], serde_json::json!([]), "{plan}");
        assert_eq!(super::selected(&plan), expected, "{plan}");
        assert_eq!(plan["fallback_triggered"], false);
    }
}

#[test]
fn php_namespace_keyword_is_case_insensitive() {
    let root = fixture("issue-10124");
    for caller in ["src/Lower.php", "src/Upper.php", "src/Mixed.php"] {
        assert_eq!(
            paths(&root, DEFAULT, "dependencies", caller),
            ["src/Foo.php"],
            "{caller}"
        );
    }
    assert_eq!(
        paths(&root, DEFAULT, "dependencies", "tests/MockTest.php"),
        ["src/Foo.php", "tests/Base.php"]
    );
}

#[test]
fn php_call_sites_choose_the_app_per_class() {
    let root = fixture("issue-10124");
    let shared = "shared/Both.php";
    let expected = ["src/Caller.php", "src/Imports.php", "tests/CallerTest.php"];
    let local = [
        "src/Caller.php",
        "src/Imports.php",
        "src/Lower.php",
        "src/Mixed.php",
        "src/Upper.php",
        "tests/CallerTest.php",
        "tests/MockTest.php",
    ];
    for (file, name, callers) in [
        (shared, "Foo", &[][..]),
        (shared, "Bar", &expected[..]),
        ("src/Foo.php", "Foo", &local[..]),
    ] {
        let args = ["call-sites", file, name, "--format", "json"];
        let result: Value = serde_json::from_str(&query(&root, DEFAULT, &args)).unwrap();
        let actual: Vec<_> = result["callSites"]
            .as_array()
            .unwrap()
            .iter()
            .map(|site| site["file"].as_str().unwrap())
            .collect();
        assert_eq!(actual, callers, "{result}");
    }
    assert_eq!(
        paths(&root, DEFAULT, "dependencies", "src/Imports.php"),
        [shared, "src/Foo.php"]
    );
    let dependents = paths(&root, DEFAULT, "dependents", shared);
    for caller in expected {
        assert!(
            dependents.iter().any(|path| path == caller),
            "{dependents:?}"
        );
    }
    let args = [
        "tests",
        "plan",
        "php",
        "--format",
        "paths",
        "--changed-file",
        shared,
    ];
    assert_eq!(query(&root, DEFAULT, &args).trim(), "tests/CallerTest.php");
}

fn ci_service_plan(root: &std::path::Path, config: &str, file: &str) -> Value {
    let output = query(
        root,
        config,
        &[
            "tests",
            "plan", "php",
            "--full-suite-threshold=off",
            "--environment",
            "ci",
            "--changed-file",
            file,
            "--format",
            "json",
        ],
    );
    serde_json::from_str(&output).unwrap()
}

#[test]
fn symfony_incomplete_services_preserve_picks_and_widen_importers() {
    let root = fixture("issue-9929-review").join("matrix");
    let transitive = ci_service_plan(&root, DEFAULT, "config/services.yaml");
    assert_eq!(transitive["fallback_triggered"], true, "{transitive}");
    for case in [
        "unsupported",
        "missing",
        "entry",
        "resource",
        "declaration",
        "exclusion",
        "file",
        "environment",
        "complete",
    ] {
        for file in [
            format!("config/{case}.yml"),
            format!("config/via-{case}.yaml"),
        ] {
            let plan = ci_service_plan(&root, DEFAULT, &file);
            let incomplete = case != "complete";
            assert_eq!(plan["fallback_triggered"], incomplete, "{file}: {plan}");
            if incomplete {
                assert_eq!(
                    super::selected(&plan),
                    ["tests/MailerTest.php", "tests/OrderTest.php"],
                    "{file}"
                );
                assert_eq!(
                    plan["groups"].as_array().unwrap().last().unwrap()["selected"],
                    serde_json::json!(["tests/MailerTest.php"]),
                    "{file}: {plan}"
                );
            } else {
                assert_eq!(super::selected(&plan), ["tests/OrderTest.php"], "{file}");
                assert!(!plan["warnings"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|w| w["file"] == "config/complete.yml"));
            }
        }
    }
}

#[test]
fn symfony_partial_lists_only_add_the_unrelated_test_by_fallback() {
    let root = fixture("issue-9929-review").join("partial");
    for file in ["config/services.yaml", "config/directory.yml"] {
        let plan = ci_service_plan(&root, "ci.yml", file);
        assert_eq!(plan["fallback_triggered"], true, "{plan}");
        assert_eq!(
            plan["groups"][1]["selected"],
            serde_json::json!(["tests/OtherTest.php"])
        );
        assert_eq!(super::selected(&plan).len(), 3);
    }
}

#[test]
fn symfony_symbol_gaps_report_service_errors() {
    let root = fixture("issue-9929-review").join("matrix");
    let output = query(
        &root,
        DEFAULT,
        &["call-sites", "src/Order.php", "Order", "--format", "json"],
    );
    let result: Value = serde_json::from_str(&output).unwrap();
    assert_eq!(result["partial"], true);
    let gaps = result["incompleteFiles"].as_array().unwrap();
    assert_eq!(gaps.len(), 8, "{result}");
    for (name, detail) in [
        ("file", "got file ../src/Order.php"),
        ("missing", "absent.yaml"),
    ] {
        let file = format!("config/{name}.yml");
        let gap = gaps.iter().find(|g| g["file"] == file).unwrap();
        assert!(gap["message"].as_str().unwrap().contains(detail), "{gap}");
    }
}

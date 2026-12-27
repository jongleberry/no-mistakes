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
            "plan",
            "php",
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
        "plan",
        "php",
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
    let args = ["tests", "plan", "php", "--format", "paths"];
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

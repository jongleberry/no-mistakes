use super::{controller_fixture, run};

#[test]
fn symfony_defaults_and_invoke_follow_effective_methods() {
    for (fixture, expected, gap) in [
        (
            "symfony-defaults",
            vec![
                "/v1",
                "/v1/admin/users",
                "/v1/blog/archive",
                "/v1/blog/archive/{year}",
                "/v1/blog/archive/{year}/{month}",
                "/v1/blog/archives",
                "/v1/blog/archives/{year}",
                "/v1/blog/archives/{year}/{month}",
                "/v1/blog/pages",
                "/v1/blog/pages/{page}",
                "/v1/blog/{year}/entry/{id}",
                "/v1/search",
                "/v1/search/{term}",
                "/v1/{locale}",
            ],
            false,
        ),
        (
            "symfony-compound",
            vec![
                "/articles/{slug}",
                "/articles/{slug}.{_format}",
                "/blog/{page}/comments",
                "/feed",
                "/feed/{category}",
                "/feed/{category}.{_format}",
                "/issue/{id}",
                "/issue/{id}-{rev}",
            ],
            false,
        ),
        (
            "symfony-unresolved",
            vec!["/list/{page}", "/more/{page}", "/more/{page}/{size}"],
            true,
        ),
        ("symfony-computed", vec!["/ping"], true),
    ] {
        let root = controller_fixture(fixture);
        let output = run(&[
            "server",
            "routes",
            "--root",
            root.to_str().unwrap(),
            "--format",
            "json",
        ]);
        let warnings = String::from_utf8(output.stderr).unwrap();
        assert_eq!(
            warnings
                .matches("Symfony route defaults are unresolved")
                .count(),
            if fixture == "symfony-unresolved" {
                2
            } else {
                0
            },
            "{warnings}"
        );
        assert!(output.status.success(), "{warnings}");
        let rows: Vec<serde_json::Value> = serde_json::from_slice(&output.stdout).unwrap();
        let mut paths: Vec<_> = rows.iter().map(|r| r["route"].as_str().unwrap()).collect();
        paths.sort_unstable();
        assert_eq!(paths, expected, "{fixture}");
        assert_eq!(
            warnings.contains("Symfony route loader prefix may be missing"),
            gap,
            "{warnings}"
        );
    }
}

#[test]
fn symfony_defaults_select_controller_clients() {
    for (fixture, controllers) in [
        ("symfony-defaults", &["Blog", "Admin", "Search", "Home"][..]),
        ("symfony-compound", &["News", "Comments"]),
        ("symfony-computed", &["Ping"]),
    ] {
        let root = controller_fixture(fixture);
        for controller in controllers {
            let output = run(&[
                "tests",
                "plan",
                "php",
                "--root",
                root.to_str().unwrap(),
                "--changed-file",
                &format!("php/src/{controller}.php"),
                "--full-suite-threshold",
                "off",
                "--format",
                "json",
            ]);
            assert!(output.status.success(), "{output:?}");
            let plan: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
            let test = &plan["selected_tests"][0];
            assert_eq!(test["test_file"], "php/tests/RoutesTest.php", "{plan}");
            if fixture == "symfony-computed" {
                // The public prefix is unknown, so the client is retained conservatively.
                assert_eq!(plan["fallback_triggered"], true, "{plan}");
            } else {
                assert_eq!(
                    test["reasons"][0]["via"],
                    serde_json::json!(["http"]),
                    "{plan}"
                );
            }
        }
    }
}

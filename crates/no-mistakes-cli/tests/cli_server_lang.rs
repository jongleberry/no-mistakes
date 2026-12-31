use std::path::PathBuf;
use std::process::{Command, Output};

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_no-mistakes"))
}

fn lang_fixture(name: &str) -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/lang-frontends")
            .join(name),
    )
}

fn run(args: &[&str]) -> Output {
    Command::new(bin())
        .args(args)
        .output()
        .expect("no-mistakes should run")
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).expect("stdout should be utf8")
}

#[test]
fn server_routes_json_lists_go_http_literals() {
    let root = lang_fixture("go-http");
    let output = run(&[
        "server",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
        "routes",
    ]);
    assert!(output.status.success(), "{}", stdout(&output));
    let json: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert!(json
        .as_array()
        .unwrap()
        .iter()
        .any(|route| route["route"] == "/health"));
}

#[test]
fn kafka_language_edges_agree_across_queues_and_dependents() {
    let root = lang_fixture("kafka-languages");
    let root = root.to_str().unwrap();
    let queues = run(&["queues", "--root", root, "--format", "json", "edges"]);
    assert!(queues.status.success(), "{}", stdout(&queues));
    let queue_json: serde_json::Value = serde_json::from_str(&stdout(&queues)).unwrap();
    let mut jobs = std::collections::BTreeSet::new();
    for edge in queue_json.as_array().unwrap() {
        for endpoint in [edge["from"].as_str(), edge["to"].as_str()]
            .into_iter()
            .flatten()
        {
            if let Some((_, job)) = endpoint.rsplit_once('#') {
                jobs.insert(job.to_string());
            }
        }
    }
    assert_eq!(
        jobs,
        std::collections::BTreeSet::from([
            "billing:mail.welcome".to_string(),
            "mail:mail.welcome".to_string(),
            "notifications:mail.welcome".to_string(),
        ])
    );
    let dependents = run(&[
        "dependents",
        "clusters/billing/consume.go",
        "go/consume.go",
        "--root",
        root,
        "--relationship",
        "queue",
        "--depth",
        "2",
        "--format",
        "json",
    ]);
    assert!(dependents.status.success(), "{}", stdout(&dependents));
    let dependent_json = stdout(&dependents);
    assert!(dependent_json.contains("billing:mail.welcome"));
    assert!(dependent_json.contains("mail:mail.welcome"));
    assert!(!dependent_json.contains("notifications:mail.welcome"));
    assert!(!dependent_json.contains('*'));
}

#[test]
fn queues_edges_json_lists_celery_jobs() {
    let root = lang_fixture("python-celery-django");
    let output = run(&[
        "queues",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
        "edges",
    ]);
    assert!(output.status.success(), "{}", stdout(&output));
    let json: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert!(json
        .as_array()
        .unwrap()
        .iter()
        .any(|edge| { edge["kind"] == "queue-enqueue" || edge["kind"] == "queue-worker" }));
}

#[test]
fn native_reference_edges_isolate_delegate_calls_macros_and_strings() {
    let root = lang_fixture("non-ts-symbols");
    for (file, via, expected) in [
        (
            "dotnet/App/Callback.cs",
            "dotnet-ref",
            vec!["dotnet/App/Relay.cs"],
        ),
        (
            "swift/Sources/App/Signals.swift",
            "swift-ref",
            vec![
                "swift/Sources/App/Tagged.swift",
                "swift/Sources/App/Transmit.swift",
            ],
        ),
        ("swift/Sources/Orbit/Orbit.swift", "swift-ref", vec![]),
    ] {
        let output = run(&[
            "dependents",
            "--root",
            root.to_str().unwrap(),
            file,
            "--format",
            "json",
        ]);
        assert!(output.status.success(), "{}", stdout(&output));
        let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        let paths: Vec<_> = json["files"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|row| {
                row["via"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|kind| kind == via)
            })
            .map(|row| row["path"].as_str().unwrap())
            .collect();
        assert_eq!(paths, expected, "{file}");
    }
}

#[test]
fn go_interfaces_warn_without_losing_valid_dependents() {
    let root = lang_fixture("go-interfaces");
    let output = Command::new(bin())
        .current_dir(root)
        .args([
            "dependents",
            "app/contract/read.go",
            "--root",
            ".",
            "--format",
            "paths",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        stdout(&output).lines().collect::<Vec<_>>(),
        ["app/ink/mark.go", "app/ink/pen.go"]
    );
    assert!(String::from_utf8_lossy(&output.stderr)
        .replace('\\', "/")
        .contains("app/controls/broken.go: could not parse Go method sets"));
}

#[test]
fn go_interfaces_resolve_package_aliases_before_matching() {
    let output = Command::new(bin())
        .current_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/go-aliases"))
        .args([
            "dependents",
            "app/contract/read.go",
            "--root",
            ".",
            "--format",
            "paths",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        stdout(&output).lines().collect::<Vec<_>>(),
        ["app/ink/pen.go"]
    );
    assert!(!String::from_utf8_lossy(&output.stderr).contains("could not analyze"));
}

#[test]
fn controller_routes_keep_methods_mounts_and_http_test_impact() {
    let root = controller_fixture("controller-routes");
    let query = |args: &[&str]| {
        let output = run(&[
            args,
            &["--root", root.to_str().unwrap(), "--format", "json"],
        ]
        .concat());
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(output.status.success(), "{stderr}");
        if args.first() == Some(&"server") {
            for warning in [
                "Spring mapping method",
                "Spring mapping path",
                "Symfony route loader prefix may be missing",
            ] {
                assert!(stderr.contains(warning), "{stderr}");
            }
        }
        serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap()
    };
    let routes = query(&["server", "routes"]);
    let paths = routes
        .as_array()
        .unwrap()
        .iter()
        .map(|r| (r["method"].as_str().unwrap(), r["route"].as_str().unwrap()))
        .collect::<Vec<_>>();
    assert_eq!(
        paths,
        [
            ("POST", "/shop/bins"),
            ("GET", "/shop/bins"),
            ("HEAD", "/shop/bins"),
            ("*", "/shop/unknown"),
            ("GET", "/clinic/vets.json"),
            ("GET", "/api/store/bins"),
            ("GET", "/{locale}/store/bins"),
            ("POST", "/ping")
        ]
    );
    let edges = query(&["server", "edges"]);
    for (framework, file, url, client) in [
        (
            "java",
            "java/Bins.java",
            "/shop/bins",
            "java/src/test/java/BinsTest.java",
        ),
        (
            "kotlin",
            "kotlin/Vets.kt",
            "/clinic/vets.json",
            "kotlin/src/test/kotlin/VetsTest.kt",
        ),
        (
            "php",
            "php/src/Controller/Store.php",
            "/{locale}/store/bins",
            "php/tests/StoreTest.php",
        ),
    ] {
        assert!(edges
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["from"] == file && e["to"] == url && e["kind"] == "server-route"));
        let deps = query(&["dependents", file, "--relationship", "http"]);
        assert_eq!(deps["files"].as_array().unwrap().len(), 1, "{deps}");
        assert_eq!(deps["files"][0]["path"], client);
        let plan = query(&["tests", "plan", framework, "--changed-file", file]);
        assert_eq!(plan["fallback_triggered"], false, "{plan}");
        assert_eq!(plan["selected_tests"].as_array().unwrap().len(), 1);
        let test = &plan["selected_tests"][0];
        assert_eq!(test["test_file"], client);
        assert_eq!(test["reasons"][0]["via"], serde_json::json!(["http"]));
    }
}

#[test]
fn controller_recovery_selects_each_matching_client() {
    let root = controller_fixture("controller-recovery");
    let query = |args: &[&str]| {
        let output = run(&[
            args,
            &["--root", root.to_str().unwrap(), "--format", "json"],
        ]
        .concat());
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(output.status.success(), "{stderr}");
        if args.first() == Some(&"server") {
            for expected in [
                "Spring mapping path",
                "Spring mapping method",
                "Symfony route methods",
                "Cannot parse Symfony routes YAML",
                "Cannot parse Symfony routes PHP",
                "Symfony route path",
            ] {
                assert!(stderr.contains(expected), "{stderr}");
            }
        }
        serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap()
    };
    let report = query(&["server", "routes"]);
    let routes = report
        .as_array()
        .unwrap()
        .iter()
        .map(|r| (r["method"].as_str().unwrap(), r["route"].as_str().unwrap()))
        .collect::<Vec<_>>();
    assert_eq!(
        routes,
        [
            ("GET", r"/re/{id:\d+}"),
            ("*", "/write"),
            ("GET", r"/visits/{id:\d+}"),
            ("*", "/save"),
            ("*", "/inline/{id}"),
            ("*", "/pages"),
            ("*", "/pages/{page}"),
            ("GET", "/method-const"),
            ("*", "/unknown-method"),
            ("*", "/nested"),
            ("*", "/nested/alias"),
            ("*", "/nested/inherited"),
            ("GET", "/items/{id}"),
            ("*", "/articles"),
            ("*", "/items"),
            ("*", "/home"),
            ("*", "/orders"),
            ("*", "/ping"),
            ("GET", "/shop/status"),
            ("GET", "/store/status"),
            ("GET", "/kept"),
        ]
    );
    let edges = query(&["server", "edges"]);
    for (controller, clients) in [
        ("java/Numbers.java", vec!["Read", "Write"]),
        ("kotlin/Visits.kt", vec!["Read", "Write"]),
        ("php/src/Methods.php", vec!["Const", "Unknown"]),
        ("php/src/Inline.php", vec!["Default", "Inline", "Page"]),
        ("php/src/Store.php", vec!["StoreStatus"]),
        ("php/src/Shop.php", vec!["ShopStatus"]),
        ("php/src/Unknown.php", vec!["Local"]),
    ] {
        assert!(edges
            .as_array()
            .unwrap()
            .iter()
            .any(|edge| edge["from"] == controller));
        let framework = controller.split('/').next().unwrap();
        let deps = query(&["dependents", controller, "--relationship", "http"]);
        let plan = query(&["tests", "plan", framework, "--changed-file", controller]);
        assert_eq!(plan["fallback_triggered"], false, "{plan}");
        let filenames = |rows: &serde_json::Value, key: &str| {
            let mut names = rows
                .as_array()
                .unwrap()
                .iter()
                .map(|item| {
                    let path = item[key].as_str().unwrap();
                    std::path::Path::new(path)
                        .file_stem()
                        .unwrap()
                        .to_str()
                        .unwrap()
                        .strip_suffix("Test")
                        .unwrap()
                        .to_owned()
                })
                .collect::<Vec<_>>();
            names.sort();
            names
        };
        assert_eq!(filenames(&deps["files"], "path"), clients, "{controller}");
        assert_eq!(
            filenames(&plan["selected_tests"], "test_file"),
            clients,
            "{controller}"
        );
    }
}

fn controller_fixture(name: &str) -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/server-ast-routes")
            .join(name)
            .join("fixture"),
    )
}

#[test]
fn symfony_joins_locales_and_retains_uncertain_imports() {
    let root = controller_fixture("controller-locales");
    let output = run(&[
        "server",
        "routes",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    let warnings = String::from_utf8(output.stderr).unwrap();
    assert!(output.status.success(), "{warnings}");
    let routes: Vec<serde_json::Value> = serde_json::from_slice(&output.stdout).unwrap();
    let mut paths = routes
        .iter()
        .map(|row| row["route"].as_str().unwrap())
        .collect::<Vec<_>>();
    paths.sort_unstable();
    assert_eq!(
        paths,
        [
            "/Php",
            "/Yaml",
            "/all/east",
            "/all/west",
            "/api/Yaml",
            "/en/bye",
            "/en/common",
            "/en/hello",
            "/fr/bonjour",
            "/fr/common",
            "/fr/salut",
            "/web/Php",
        ]
    );
    assert_eq!(
        warnings.matches("Symfony route locales differ").count(),
        2,
        "{warnings}"
    );
    assert_eq!(
        warnings
            .matches("Symfony route loader prefix may be missing")
            .count(),
        2,
        "{warnings}"
    );
}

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

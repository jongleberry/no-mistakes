//! A source file that is not UTF-8: used where its compiler accepts it, and
//! reported where it does not.
use super::common::{fixture, run, stdout};
use super::{plan, selected_files};
use serde_json::Value;
use std::path::Path;

/// Per language: a UTF-8 target, a Latin-1 target, and the two tests that
/// import both. The first test is Latin-1 and the second is its UTF-8 twin.
const ACCEPTED: [(&str, [&str; 2], [&str; 2]); 6] = [
    (
        "java",
        [
            "java/src/main/java/demo/shop/Money.java",
            "java/src/main/java/demo/shop/Price.java",
        ],
        [
            "java/src/test/java/demo/till/Latin1Test.java",
            "java/src/test/java/demo/till/Utf8Test.java",
        ],
    ),
    (
        "kotlin",
        [
            "kotlin/src/main/kotlin/demo/shop/Money.kt",
            "kotlin/src/main/kotlin/demo/shop/Price.kt",
        ],
        [
            "kotlin/src/test/kotlin/demo/till/Latin1Test.kt",
            "kotlin/src/test/kotlin/demo/till/Utf8Test.kt",
        ],
    ),
    (
        "php",
        ["php/src/Money.php", "php/src/Price.php"],
        ["php/tests/Latin1Test.php", "php/tests/Utf8Test.php"],
    ),
    (
        "rails",
        ["ruby/app/models/money.rb", "ruby/app/models/price.rb"],
        ["ruby/test/latin1_test.rb", "ruby/test/utf8_test.rb"],
    ),
    (
        "dart",
        ["dart/lib/money.dart", "dart/lib/price.dart"],
        ["dart/test/latin1_test.dart", "dart/test/utf8_test.dart"],
    ),
    (
        "python",
        ["python/money.py", "python/price.py"],
        ["python/test_latin1.py", "python/test_utf8.py"],
    ),
];

/// Per language: a target, the test that imports it, and the file that the
/// compiler rejects.
const REJECTED: [(&str, &str, &str, &str); 6] = [
    (
        "go",
        "go/money/money.go",
        "go/clean/clean_test.go",
        "go/latin1/latin1_test.go",
    ),
    (
        "cargo",
        "rust/src/money.rs",
        "rust/tests/clean.rs",
        "rust/tests/latin1.rs",
    ),
    (
        "elixir",
        "elixir/lib/shop/money.ex",
        "elixir/test/clean_test.exs",
        "elixir/test/latin1_test.exs",
    ),
    (
        "python",
        "python/money.py",
        "python/test_clean.py",
        "python/test_undeclared.py",
    ),
    (
        "java",
        "java/src/main/java/demo/shop/Money.java",
        "java/src/test/java/demo/till/CleanTest.java",
        "java/src/test/java/demo/till/Utf16Test.java",
    ),
    (
        "dart",
        "dart/lib/money.dart",
        "dart/test/money_test.dart",
        "dart/pubspec.yaml",
    ),
];

fn json(args: &[&str]) -> Value {
    let output = run(args);
    assert!(output.status.success(), "{output:?}");
    serde_json::from_str(&stdout(&output)).unwrap()
}

fn dependents(root: &Path, file: &str, extra: &[&str]) -> Value {
    let root = root.to_str().unwrap();
    let mut args = vec!["dependents", file, "--root", root, "--format", "json"];
    args.extend(extra);
    json(&args)
}

fn sorted_files<'a>(entries: &'a Value, key: &str, kind: [&str; 2]) -> Vec<&'a str> {
    let mut files: Vec<_> = entries[key]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|entry| entry[kind[0]] == kind[1])
        .map(|entry| entry["file"].as_str().unwrap())
        .collect();
    files.sort_unstable();
    files
}

fn unread(report: &Value) -> Vec<&str> {
    sorted_files(report, "diagnostics", ["kind", "unreadable-source"])
}

fn warned(plan: &Value) -> Vec<&str> {
    sorted_files(plan, "warnings", ["type", "unreadable-source"])
}

/// `rust/tests/latin1.rs` is not UTF-8. Save it under another name so CodeQL's
/// Rust analyzer does not panic when indexing Cargo packages in the repo.
fn rejected_sources_fixture() -> tempfile::TempDir {
    let copy = crate::saved_fixture::materialize_path(&fixture("rejected-sources"));
    let latin1 = copy.path().join("rust/tests/latin1.rs");
    std::fs::rename(latin1.with_extension("rs.fixture"), latin1).unwrap();
    copy
}

#[test]
fn a_latin1_file_keeps_its_edges_where_the_compiler_accepts_it() {
    let root = fixture("latin1-sources");
    for (framework, targets, tests) in ACCEPTED {
        for target in targets {
            let report = dependents(&root, target, &[]);
            let files = report["files"].as_array().unwrap();
            for test in tests {
                assert!(files.iter().any(|file| file["path"] == test), "{report}");
            }
            assert_eq!(report["diagnostics"], serde_json::json!([]), "{report}");

            let plan = plan(framework, &root, target);
            assert_eq!(plan["fallback_triggered"], false, "{plan}");
            assert_eq!(selected_files(&plan), tests, "{plan}");
            assert!(plan["warnings"].as_array().unwrap().is_empty(), "{plan}");
        }
    }
}

#[test]
fn a_file_its_compiler_rejects_is_reported() {
    let copy = rejected_sources_fixture();
    let root = copy.path();
    for (framework, target, test, rejected) in REJECTED {
        let plan = plan(framework, root, target);
        if framework == "cargo" {
            // Cargo builds a discovered test that does not parse, so what it uses is unknown.
            assert_eq!(selected_files(&plan), [test, rejected], "{plan}");
        } else {
            assert_eq!(selected_files(&plan), [test], "{plan}");
        }
        if framework == "python" {
            assert!(warned(&plan).is_empty(), "{plan}");
            let pytest = ["type", "python-fixture-unanalyzable"];
            assert_eq!(sorted_files(&plan, "warnings", pytest), [rejected]);
        } else {
            assert_eq!(warned(&plan), [rejected], "{plan}");
        }
    }

    let mut every: Vec<_> = REJECTED.iter().map(|case| case.3).collect();
    every.sort_unstable();
    let java = REJECTED[4].1;
    let root_arg = root.to_str().unwrap();
    let union = json(&[
        "tests",
        "plan", "--full-suite-threshold=off",
        "--changed-file",
        java,
        "--root",
        root_arg,
        "--json",
    ]);
    assert_eq!(warned(&union), every, "{union}");
    let impact = json(&["tests", "impact", java, "--root", root_arg, "--json"]);
    assert_eq!(warned(&impact), every, "{impact}");
}

#[test]
fn dependents_reports_unread_files_of_the_languages_it_follows() {
    let copy = rejected_sources_fixture();
    let root = copy.path();
    let java = REJECTED[4];
    let all = dependents(root, java.1, &[]);
    let go = ["kind", "unanalyzable-go-source"];
    assert_eq!(sorted_files(&all, "diagnostics", go), [REJECTED[0].3]);
    let mut others: Vec<_> = REJECTED[1..].iter().map(|case| case.3).collect();
    others.sort_unstable();
    assert_eq!(unread(&all), others, "{all}");

    let only_java = dependents(root, java.1, &["--relationship", "java"]);
    assert_eq!(unread(&only_java), [java.3], "{only_java}");
    let only_imports = dependents(root, java.1, &["--relationship", "import"]);
    assert_eq!(
        only_imports["diagnostics"],
        serde_json::json!([]),
        "{only_imports}"
    );
}

#[test]
fn a_go_mod_that_cannot_be_decoded_is_reported() {
    let root = fixture("rejected-manifests");
    let all = dependents(&root, "money.go", &[]);
    assert_eq!(unread(&all), ["Cargo.toml", "go.mod"], "{all}");
    let go = dependents(&root, "money.go", &["--relationship", "go"]);
    assert_eq!(unread(&go), ["go.mod"], "{go}");
}

#[test]
fn a_latin1_go_mod_keeps_its_module_edges_without_warning() {
    let root = fixture("rejected-sources");
    let report = dependents(&root, REJECTED[0].1, &["--relationship", "go"]);
    let files = report["files"].as_array().unwrap();
    assert!(
        files.iter().any(|file| file["path"] == REJECTED[0].2),
        "{report}"
    );
    assert!(unread(&report).is_empty(), "{report}");
}

#[test]
fn a_cargo_plan_and_explanation_name_an_unreadable_manifest() {
    let root = fixture("rejected-manifests");
    let plan = plan("cargo", &root, "src/lib.rs");
    assert_eq!(warned(&plan), ["Cargo.toml"], "{plan}");

    let why = run(&[
        "tests",
        "why",
        "src/lib.rs",
        "--framework",
        "cargo",
        "--changed",
        "src/lib.rs",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert_eq!(why.status.code(), Some(2), "{why:?}");
    let error = String::from_utf8_lossy(&why.stderr);
    assert!(
        error.contains("cannot explain the test") && error.contains("Cargo.toml"),
        "{error}"
    );
}

#[test]
fn http_route_and_queue_queries_report_unread_files_of_every_language() {
    let root = fixture("unread-http-callers");
    let both = ["go/latin1_client.go", "python/latin1_client.py"];
    for relationship in ["http", "route", "queue"] {
        let report = dependents(&root, "python/api.py", &["--relationship", relationship]);
        assert_eq!(unread(&report), both, "{report}");
        if relationship == "http" {
            let files = report["files"].as_array().unwrap();
            let paths: Vec<_> = files.iter().map(|file| &file["path"]).collect();
            assert_eq!(paths, ["go/client.go", "python/client.py"], "{report}");
        }
    }
    // The Go relationship has its own diagnostic, so the file is named once.
    let go = dependents(&root, "go/client.go", &["--relationship", "go"]);
    assert!(unread(&go).is_empty(), "{go}");
    let kind = ["kind", "unanalyzable-go-source"];
    assert_eq!(sorted_files(&go, "diagnostics", kind), both[..1], "{go}");
}

#[test]
fn a_linked_folder_is_not_an_unread_source() {
    let root = fixture("queue-linked-folder");
    let report = dependents(&root, "shared/config.ts", &[]);
    assert_eq!(report["files"][0]["path"], "workers/mail.ts", "{report}");
    assert_eq!(report["diagnostics"], serde_json::json!([]), "{report}");
}

#[test]
fn a_cargo_explanation_keeps_its_path_and_names_the_unread_file() {
    let copy = rejected_sources_fixture();
    let root = copy.path();
    let why = |changed: &str| {
        run(&[
            "tests",
            "why",
            REJECTED[1].2,
            "--framework",
            "cargo",
            "--changed",
            changed,
            "--root",
            root.to_str().unwrap(),
            "--format",
            "json",
        ])
    };
    let found = why(REJECTED[1].1);
    assert!(found.status.success(), "{found:?}");
    let steps: Value = serde_json::from_str(&stdout(&found)).unwrap();
    let path = &steps[REJECTED[1].1];
    assert_eq!(path[1]["node"], REJECTED[1].2, "{steps}");
    let reason = path[0]["fallback_reason"].as_str().unwrap();
    assert!(reason.contains(REJECTED[1].3), "{reason}");

    // The unread file could hold the path, so "no path" would be a guess.
    let missing = why("rust/Cargo.lock");
    assert!(!missing.status.success(), "{missing:?}");
    let error = String::from_utf8_lossy(&missing.stderr);
    assert!(
        error.contains("cannot explain the test") && error.contains(REJECTED[1].3),
        "{error}"
    );
}

#[cfg(unix)]
#[test]
fn a_file_without_read_permission_is_reported_in_every_language() {
    use std::os::unix::fs::PermissionsExt;

    let copy = crate::saved_fixture::materialize_path(&fixture("latin1-sources"));
    let set_mode = |file: &str, mode| {
        let permissions = std::fs::Permissions::from_mode(mode);
        std::fs::set_permissions(copy.path().join(file), permissions).unwrap();
    };
    let denied = ACCEPTED.map(|(_, _, tests)| tests[1]);
    denied.iter().for_each(|file| set_mode(file, 0o000));
    // Root can read every file, so there is nothing to observe.
    if std::fs::read(copy.path().join(denied[0])).is_ok() {
        return;
    }
    for (framework, targets, tests) in ACCEPTED {
        let relationship = if framework == "rails" {
            "ruby"
        } else {
            framework
        };
        let report = dependents(copy.path(), targets[0], &["--relationship", relationship]);
        assert_eq!(unread(&report), [tests[1]], "{report}");
        let plan = plan(framework, copy.path(), targets[0]);
        assert_eq!(selected_files(&plan), [tests[0]], "{plan}");
        let kind = if framework == "python" {
            "python-fixture-unanalyzable"
        } else {
            "unreadable-source"
        };
        assert_eq!(sorted_files(&plan, "warnings", ["type", kind]), [tests[1]]);
    }
    denied.iter().for_each(|file| set_mode(file, 0o644));
}

#[cfg(unix)]
#[test]
fn a_queue_file_without_read_permission_is_reported() {
    use std::os::unix::fs::PermissionsExt;

    let copy = crate::saved_fixture::materialize_path(&fixture("kafka-latin1"));
    let producer = "java/Utf8Producer.java";
    let path = copy.path().join(producer);
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read(&path).is_ok() {
        return;
    }
    let consumer = "java/Utf8Consumer.java";
    let report = dependents(copy.path(), consumer, &["--relationship", "queue"]);
    assert_eq!(unread(&report), [producer], "{report}");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
}

#[test]
fn queues_edges_reads_other_encodings() {
    let root = fixture("kafka-latin1");
    let report = json(&[
        "queues",
        "edges",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    let text = report.to_string();
    for file in [
        "csharp/Utf16Producer.cs",
        "csharp/Utf16Consumer.cs",
        "java/Latin1Producer.java",
        "java/Latin1Consumer.java",
        "php/latin1_producer.php",
    ] {
        assert!(text.contains(file), "{file}: {report}");
    }
}

#[test]
fn dart_http_reports_unreadable_caller_without_dropping_clean_caller() {
    let base = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/unreadable-dart-http");
    let broken = dependents(&base.join("fixture"), "server/routes.ts", &["--relationship", "http"]);
    let broken_files: Vec<_> = broken["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|file| file["path"].as_str().unwrap())
        .collect();
    assert_eq!(broken_files, ["dart_client/lib/ok_client.dart"], "{broken}");
    assert_eq!(unread(&broken), ["dart_client/lib/broken_client.dart"], "{broken}");

    let clean = dependents(&base.join("clean"), "server/routes.ts", &["--relationship", "http"]);
    let mut clean_files: Vec<_> = clean["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|file| file["path"].as_str().unwrap())
        .collect();
    clean_files.sort_unstable();
    assert_eq!(
        clean_files,
        ["dart_client/lib/broken_client.dart", "dart_client/lib/ok_client.dart"],
        "{clean}"
    );
    assert_eq!(clean["diagnostics"], serde_json::json!([]), "{clean}");
}

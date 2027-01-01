//! One root and one file, spelled in every way that names them.

use std::path::{Path, PathBuf};
use std::process::Command;

fn project(name: &str) -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/node-api")
            .join(name)
            .join("fixture"),
    )
}

fn root() -> PathBuf {
    project("path-spellings")
}

/// The exit code and the JSON of one command that runs in the folder `root`.
fn run(root: &Path, args: &[&str]) -> (Option<i32>, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(args)
        .arg("--json")
        .current_dir(root)
        .output()
        .unwrap();
    assert!(
        output.stderr.is_empty(),
        "{args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    (output.status.code(), stdout)
}

fn json(args: &[&str]) -> String {
    run(&root(), args).1
}

/// Each way to name `file` other than its root-relative path.
fn spellings(root: &Path, file: &str) -> [String; 3] {
    [
        format!("./{file}"),
        format!("../fixture/{file}"),
        root.join(file).to_string_lossy().into_owned(),
    ]
}

#[test]
fn a_relative_root_gives_the_result_of_the_absolute_root() {
    let absolute = root().to_string_lossy().into_owned();
    let slash = format!("{absolute}/");
    for (command, contains) in [
        (&["flow", "src/b.ts"][..], r#""from":"src/a.ts""#),
        (&["import-usages", "src/a.ts"], r#""path":"src/a.ts""#),
        (&["import-usages"], r#""path":"src/a.ts""#),
        (&["symbols", "src/a.ts", "--include", "both"], "src/b.ts"),
    ] {
        let expected = json(&[command, &["--root", &absolute]].concat());
        assert!(expected.contains(contains), "{command:?}: {expected}");
        assert_eq!(json(command), expected, "{command:?} without a root");
        for spelling in [".", "./", "../fixture", &slash] {
            let args = [command, &["--root", spelling]].concat();
            assert_eq!(json(&args), expected, "{args:?}");
        }
    }
}

#[test]
fn a_file_argument_may_be_relative_or_absolute() {
    for (command, file, contains) in [
        (&["queues", "edges"][..], "api/queue.ts", "#welcome"),
        (&["queues", "related"], "api/queue.ts", "#welcome"),
        (&["queues", "related"], "api/queue.ts#welcome", "#welcome"),
        (&["server", "routes"], "api/server.ts", "/api/orders"),
        (&["server", "edges"], "api/server.ts", "/api/orders"),
        (&["server", "related"], "api/server.ts", "/api/orders"),
        (&["react", "analyze"], "components/button.tsx", "Button"),
        (&["react", "analyze"], "components/*.tsx", "Button"),
        (
            &["react", "usages", "components/button.tsx", "--scan"],
            "app/*.tsx",
            r#""file":"app/page.tsx""#,
        ),
        (&["data-pw", "buy", "--scan"], "components", "button.tsx"),
    ] {
        let expected = json(&[command, &[file]].concat());
        assert!(expected.contains(contains), "{command:?}: {expected}");
        for spelling in spellings(&root(), file) {
            let args = [command, &[spelling.as_str()]].concat();
            assert_eq!(json(&args), expected, "{args:?}");
        }
    }
}

#[test]
fn react_check_fails_on_a_violation_in_every_spelling() {
    let command = ["react", "check", "--assert-no-fetch"];
    for (file, code) in [("components/button.tsx", 1), ("app/orders/page.tsx", 0)] {
        let expected = run(&root(), &[&command[..], &[file]].concat());
        assert_eq!(expected.0, Some(code), "{file}: {}", expected.1);
        for spelling in spellings(&root(), file) {
            let args = [&command[..], &[spelling.as_str()]].concat();
            assert_eq!(run(&root(), &args), expected, "{args:?}");
        }
    }
}

/// `[slug]` is a character class in a glob, and `[user-id]` an invalid one.
#[test]
fn the_exact_path_of_a_dynamic_page_names_that_page() {
    let root = project("dynamic-route-targets");
    let command = ["react", "check", "--assert-no-fetch"];
    for (file, request) in [
        ("app/[slug]/page.tsx", "GET /api/orders"),
        ("app/[user-id]/page.tsx", "GET /api/users"),
    ] {
        let expected = run(&root, &[&command[..], &[file]].concat());
        assert_eq!(expected.0, Some(1), "{file}");
        assert!(expected.1.contains(request), "{file}: {}", expected.1);
        assert!(expected.1.contains(file), "{file}: {}", expected.1);
        for spelling in spellings(&root, file) {
            let args = [&command[..], &[spelling.as_str()]].concat();
            assert_eq!(run(&root, &args), expected, "{args:?}");
        }
    }
    let (code, report) = run(&root, &["react", "analyze", "app/[slug]/page.tsx"]);
    assert_eq!(code, Some(0));
    let rows: Vec<serde_json::Value> = serde_json::from_str(&report).unwrap();
    assert_eq!(rows.len(), 1, "{report}");
    assert_eq!(rows[0]["file"], "app/[slug]/page.tsx");
}

#[test]
fn a_route_argument_still_matches_as_given() {
    let routes = json(&["server", "routes", "/api/orders"]);
    assert!(routes.contains(r#""method":"get""#), "{routes}");
    assert!(!routes.contains("/api/users"), "{routes}");
    let related = json(&["server", "related", "/api/orders"]);
    assert!(related.contains("api/server.ts"), "{related}");
}

//! Reports over a project with JSX in `.js` files, one of which does not parse.

use std::path::PathBuf;
use std::process::Command;

fn fixture(name: &str) -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/nextjs-fetches")
            .join(name)
            .join("fixture"),
    )
}

/// The exit code, the JSON (null when there is none) and stderr.
fn run_in(name: &str, command: &str, args: &[&str]) -> (Option<i32>, serde_json::Value, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .arg(command)
        .args(["--root", fixture(name).to_str().unwrap(), "--json"])
        .args(args)
        .output()
        .unwrap();
    (
        output.status.code(),
        serde_json::from_slice(&output.stdout).unwrap_or_default(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

fn run(command: &str, args: &[&str]) -> (Option<i32>, serde_json::Value, String) {
    run_in("js-jsx", command, args)
}

fn field<'a>(rows: &'a serde_json::Value, name: &str) -> Vec<&'a str> {
    rows.as_array()
        .unwrap()
        .iter()
        .map(|row| row[name].as_str().unwrap())
        .collect()
}

#[track_caller]
fn names_broken(report: &serde_json::Value, stderr: &str) {
    assert_eq!(field(&report["incompleteFiles"], "file"), ["ui/Broken.js"]);
    assert_eq!(report["incompleteFiles"][0]["reason"], "parse-error");
    assert!(stderr.contains("warning: ui/Broken.js: "), "{stderr}");
}

#[test]
fn fetches_reads_js_with_jsx_and_names_the_broken_file() {
    let (code, report, stderr) = run("fetches", &[]);
    assert_eq!(code, Some(0));
    names_broken(&report, &stderr);
    let menu = report["routes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|route| route["route"] == "/menu")
        .unwrap();
    assert_eq!(field(&menu["apiCalls"], "path"), ["/api/menu"]);

    // A report that did not need the broken file does not mention it.
    let (code, report, stderr) = run("fetches", &["/menu"]);
    assert_eq!(code, Some(0));
    assert!(report.get("incompleteFiles").is_none());
    assert!(!stderr.contains("warning"), "{stderr}");
}

#[test]
fn playwright_reports_read_js_with_jsx_and_name_the_broken_file() {
    let (_, check, stderr) = run("playwright", &["check"]);
    names_broken(&check, &stderr);
    assert_eq!(
        field(&check["fetchApis"], "path"),
        ["/api/menu", "/api/other"]
    );

    let (code, edges, stderr) = run("playwright", &["edges"]);
    assert_eq!(code, Some(0));
    names_broken(&edges, &stderr);
    let fetch = |edge: &&serde_json::Value| edge["kind"] == "fetch" && edge["path"] == "/api/menu";
    let edges = edges["edges"].as_array().unwrap();
    assert_eq!(edges.iter().filter(fetch).count(), 1);

    let (code, tests, stderr) = run("playwright", &["tests"]);
    assert_eq!(code, Some(0));
    names_broken(&tests, &stderr);
    assert_eq!(tests["tests"].as_array().unwrap().len(), 4);

    let (code, related, stderr) = run("playwright", &["related", "app/menu/page.tsx"]);
    assert_eq!(code, Some(0));
    names_broken(&related, &stderr);
    assert_eq!(related["tests"], serde_json::json!(["e2e/menu.spec.ts"]));
}

#[test]
fn react_analyze_reads_js_with_jsx_and_names_the_broken_child() {
    let (code, components, stderr) = run("react", &["analyze", "app/**/page.tsx"]);
    assert_eq!(code, Some(0));
    assert!(stderr.contains("warning: ui/Broken.js: "), "{stderr}");
    let inherited = |file: &str| {
        let components = components.as_array().unwrap();
        let component = components.iter().find(|item| item["file"] == file);
        component.unwrap()["inheritedFromChildren"].clone()
    };
    assert_eq!(inherited("app/menu/page.tsx")["hasFetch"], true);
    let broken = inherited("app/broken/page.tsx");
    assert_eq!(field(&broken["incompleteFiles"], "file"), ["ui/Broken.js"]);
}

#[test]
fn react_check_prints_findings_and_exits_2_when_a_target_is_not_judged() {
    let check = |target| run("react", &["check", target, "--assert-no-fetch"]);

    let (code, findings, stderr) = check("app/**/page.tsx");
    assert_eq!(code, Some(2));
    assert_eq!(
        field(&findings, "file"),
        ["app/menu/page.tsx", "app/other/page.tsx"]
    );
    assert!(stderr.contains("warning: ui/Broken.js: "), "{stderr}");

    let (code, findings, stderr) = check("app/broken/page.tsx");
    assert_eq!(code, Some(2));
    assert!(findings.is_null());
    assert!(stderr.contains("warning: ui/Broken.js: "), "{stderr}");

    let (code, findings, stderr) = check("ui/*.js");
    assert_eq!(code, Some(2));
    assert_eq!(field(&findings, "file"), ["ui/Menu.js"]);
    assert!(stderr.contains("warning: ui/Broken.js: "), "{stderr}");

    let (code, findings, _) = check("ui/Broken.js");
    assert_eq!(code, Some(2));
    assert!(findings.is_null());
}

/// A page that renders an unread file is judged only by a `fetch` of its own.
#[test]
fn react_check_exits_2_for_an_unread_child_unless_the_target_already_fails() {
    for (target, exit, findings) in [
        ("app/child/page.tsx", 2, 0),
        ("app/grandchild/page.tsx", 2, 0),
        ("app/own/page.tsx", 1, 1),
        ("app/plain/page.tsx", 0, 0),
        ("app/{own,child}/page.tsx", 2, 1),
    ] {
        let args = ["check", target, "--assert-no-fetch"];
        let (code, found, stderr) = run_in("react-unread-child", "react", &args);
        assert_eq!(code, Some(exit), "{target}: {stderr}");
        let found = found.as_array().map_or(0, Vec::len);
        assert_eq!(found, findings, "{target}");
        let named = stderr.contains("warning: ui/Broken.tsx: ");
        assert_eq!(named, target != "app/plain/page.tsx", "{target}: {stderr}");
    }
    let (code, _, stderr) = run_in(
        "react-unread-child",
        "react",
        &["check", "app/child/page.tsx"],
    );
    assert_eq!((code, stderr.as_str()), (Some(0), ""), "the check is off");
}

/// An unread file may import the target, so the error does not say only that
/// no route reaches it.
#[test]
fn a_fetches_target_that_no_route_reaches_names_the_unread_files() {
    let (code, _, stderr) = run("fetches", &["playwright.config.ts"]);
    assert_eq!(code, Some(2));
    assert!(stderr.contains("ui/Broken.js"), "{stderr}");
}

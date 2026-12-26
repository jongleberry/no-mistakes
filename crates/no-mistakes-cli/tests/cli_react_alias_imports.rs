//! `fetches`, `react analyze`, `react check` and the render and route edges
//! follow a component imported through a tsconfig alias or a workspace package
//! the way they follow a relative import.

use serde_json::Value;
use std::path::PathBuf;
use std::process::Command;

fn root() -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/nextjs-fetches/alias-imports/fixture"),
    )
}

fn stdout(args: &[&str]) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(args)
        .current_dir(root())
        .output()
        .expect("no-mistakes should run");
    String::from_utf8(output.stdout).expect("stdout should be utf8")
}

fn json(args: &[&str]) -> Value {
    serde_json::from_str(&stdout(args)).expect("stdout should be JSON")
}

fn strings<'a>(items: &'a Value, key: &str) -> Vec<&'a str> {
    let items = items.as_array().expect("an array");
    items.iter().filter_map(|item| item[key].as_str()).collect()
}

/// Each page, the file its component comes from, and what it fetches. The
/// relative page is the control.
const FOLLOWED: [(&str, &str, &str); 8] = [
    ("relative", "src/Loader.tsx", "/api/loader"),
    ("paths-alias", "src/Loader.tsx", "/api/loader"),
    ("base-url", "src/Loader.tsx", "/api/loader"),
    ("js-extension", "src/Loader.tsx", "/api/loader"),
    ("workspace", "packages/kit/src/Kit.tsx", "/api/kit"),
    (
        "client-relative",
        "src/Button.client.tsx",
        "/api/button-client",
    ),
    (
        "client-suffix",
        "src/Button.client.tsx",
        "/api/button-client",
    ),
    ("server-suffix", "src/Card.server.tsx", "/api/card-server"),
];

/// Pages whose import is not a component this repository renders.
const QUIET: [&str; 4] = ["alias-without-target", "npm-package", "type-only", "unused"];

#[test]
fn fetches_follows_aliased_and_suffixed_imports() {
    let report = json(&["fetches", "--json"]);
    let calls = |page: &str| {
        let file = format!("app/{page}/page.tsx");
        let routes = report["routes"].as_array().unwrap();
        let route = routes.iter().find(|route| route["file"] == file.as_str());
        strings(&route.expect("a route per page")["apiCalls"], "path")
    };
    for (page, _, url) in FOLLOWED {
        assert_eq!(calls(page), [url], "{page}");
    }
    for page in QUIET {
        assert!(calls(page).is_empty(), "{page}");
    }
    assert_eq!(calls("cycle"), ["/api/cycle-a", "/api/cycle-b"]);
    // A module is followed whole, as for a relative import.
    assert_eq!(calls("helper"), ["/api/unused", "/api/used"]);
}

#[test]
fn react_analyze_names_the_same_children_for_every_import_form() {
    let report = json(&["react", "analyze", "app/**/*.tsx", "--json"]);
    let page = |name: &str| {
        let file = format!("app/{name}/page.tsx");
        let components = report.as_array().unwrap();
        let found = components.iter().find(|item| item["file"] == file.as_str());
        found.expect("a component per page").clone()
    };
    for (name, file, _) in FOLLOWED {
        let component = page(name);
        assert_eq!(strings(&component["children"], "file"), [file], "{name}");
        assert_eq!(
            component["dependencies"],
            serde_json::json!([file]),
            "{name}"
        );
        assert_eq!(
            component["inheritedFromChildren"]["hasFetch"], true,
            "{name}"
        );
    }
    for name in QUIET {
        let component = page(name);
        assert_eq!(component["children"], serde_json::json!([]), "{name}");
        assert_eq!(component["dependencies"], serde_json::json!([]), "{name}");
    }
    assert_eq!(page("cycle")["inheritedFromChildren"]["hasFetch"], true);
}

fn pages_with_a_component_that_fetches() -> Vec<String> {
    let mut pages: Vec<String> = FOLLOWED
        .iter()
        .map(|(page, _, _)| *page)
        .chain(["cycle"])
        .map(|page| format!("app/{page}/page.tsx"))
        .collect();
    pages.sort();
    pages
}

fn flagged_pages(violations: &Value) -> Vec<String> {
    let mut pages: Vec<String> = strings(violations, "file")
        .into_iter()
        .filter(|file| file.starts_with("app/"))
        .map(str::to_string)
        .collect();
    pages.sort();
    pages
}

#[test]
fn react_check_and_check_flag_the_pages_that_render_a_fetching_component() {
    let report = json(&[
        "react",
        "check",
        "app/**/*.tsx",
        "--assert-no-fetch",
        "--json",
    ]);
    assert_eq!(
        flagged_pages(&report),
        pages_with_a_component_that_fetches()
    );

    let report = json(&[
        "check",
        "--config",
        "assert-no-fetch.yml",
        "--format",
        "json",
    ]);
    assert_eq!(
        flagged_pages(&report["react"]),
        pages_with_a_component_that_fetches()
    );
}

#[test]
fn react_render_edges_reach_the_pages_that_import_through_an_alias() {
    let dependents = |file: &str| {
        let output = stdout(&[
            "dependents",
            file,
            "--relationship",
            "react",
            "--depth",
            "1",
            "--format",
            "paths",
        ]);
        output.lines().map(str::to_string).collect::<Vec<_>>()
    };
    assert_eq!(
        dependents("src/Loader.tsx"),
        [
            "app/base-url/page.tsx",
            "app/js-extension/page.tsx",
            "app/paths-alias/page.tsx",
            "app/relative/page.tsx",
        ]
    );
    assert_eq!(
        dependents("src/Button.client.tsx"),
        ["app/client-relative/page.tsx", "app/client-suffix/page.tsx"]
    );
    assert!(dependents("src/Button.tsx").is_empty());
}

#[test]
fn the_playwright_route_index_has_the_fetches_behind_an_alias() {
    let report = json(&["playwright", "edges", "--json"]);
    let fetching: Vec<&str> = report["edges"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|edge| edge["kind"] == "fetch" && edge["path"] == "/api/loader")
        .filter_map(|edge| edge["testName"].as_str())
        .collect();
    assert_eq!(fetching, ["paths-alias", "relative"]);
}

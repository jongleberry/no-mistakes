use super::common::{file_paths, fixture, run, run_json};
use serde_json::{json, Value};
use std::collections::BTreeMap;

const REQUIRE: &str = "literal-require-scopes";
const URL: &str = "module-url-references";

/// Files at depth 1, by path, with the edge kinds that reach them.
fn direct(root: &str, command: &str, file: &str) -> BTreeMap<String, String> {
    let report = run_json(&fixture(root), &[command, file, "--depth", "1"]);
    report["files"]
        .as_array()
        .expect("files")
        .iter()
        .map(|entry| {
            let via = entry["via"].as_array().expect("via");
            let kinds: Vec<&str> = via.iter().filter_map(Value::as_str).collect();
            let name = entry["path"].as_str().or(entry["module"].as_str());
            (name.expect("node").to_owned(), kinds.join("+"))
        })
        .collect()
}

fn expected(rows: &[(&str, &str)]) -> BTreeMap<String, String> {
    rows.iter()
        .map(|(file, via)| ((*file).to_owned(), (*via).to_owned()))
        .collect()
}

fn resolve_check(file: &str) -> (Option<i32>, Value) {
    let root = fixture(URL);
    let output = run(&[
        "resolve-check",
        &format!("src/{file}"),
        "--root",
        root.to_str().expect("utf8 root"),
        "--format",
        "json",
    ]);
    let report = serde_json::from_slice(&output.stdout).expect("resolve-check JSON");
    (output.status.code(), report)
}

#[test]
fn a_literal_require_is_an_edge_in_every_scope() {
    assert_eq!(
        direct(REQUIRE, "dependencies", "src/created-require.mjs"),
        expected(&[("src/price.js", "require")])
    );
    assert_eq!(
        direct(REQUIRE, "dependents", "src/price.js"),
        expected(&[
            ("src/after-return.js", "conditional-require"),
            ("src/called.js", "require"),
            ("src/case.test.js", "conditional-require"),
            ("src/class-method.ts", "conditional-require"),
            ("src/created-require.mjs", "require"),
            ("src/exported-function.ts", "require"),
            ("src/exports-member.js", "conditional-require"),
            ("src/finally.js", "conditional-require"),
            ("src/hook.test.js", "conditional-require"),
            ("src/import-equals-type.ts", "type-import"),
            ("src/import-equals.ts", "require"),
            ("src/module-exports-function.js", "conditional-require"),
            ("src/module-exports-getter.js", "conditional-require"),
            ("src/module-exports-object.js", "conditional-require"),
            ("src/module-exports-shorthand.js", "conditional-require"),
            ("src/optional-call.js", "conditional-require"),
            ("src/template.js", "conditional-require"),
            ("src/top-level.js", "require"),
            ("src/uncalled.js", "conditional-require"),
        ])
    );
}

#[test]
fn an_unproven_load_of_an_asset_or_package_keeps_its_conditional_kind() {
    assert_eq!(
        direct(REQUIRE, "dependents", "src/tax.json"),
        expected(&[
            ("src/asset-function.js", "conditional-require"),
            ("src/asset-handler.tsx", "conditional-dynamic-import"),
            ("src/asset-top-level.js", "asset"),
        ])
    );
    assert_eq!(
        direct(REQUIRE, "dependents", "packages/money/index.js"),
        expected(&[
            ("src/unrelated.test.js", "conditional-require"),
            ("src/workspace-function.js", "conditional-require"),
            ("src/workspace-top-level.js", "workspace"),
        ])
    );
    assert_eq!(
        direct(REQUIRE, "dependencies", "src/package-function.js"),
        expected(&[("dayjs", "conditional-require")])
    );
}

#[test]
fn a_call_that_is_not_a_literal_module_require_has_no_edge() {
    for file in [
        "computed.js",
        "missing-function.js",
        "module-require.js",
        "require-local.js",
        "require-parameter.js",
        "require-resolve.js",
    ] {
        let edges = direct(REQUIRE, "dependencies", &format!("src/{file}"));
        assert_eq!(edges, BTreeMap::new(), "{file}");
    }
}

#[test]
fn require_edges_follow_the_relationship_and_candidate_filters() {
    let root = fixture(REQUIRE);
    let handler = "src/exports-member.js".to_owned();
    for relationship in ["import", "import-require"] {
        let args = ["dependents", "src/price.js", "--relationship", relationship];
        assert!(
            file_paths(&run_json(&root, &args)).contains(&handler),
            "{relationship}"
        );
        // Import-only `dependencies` walks the lazy graph.
        let args = ["dependencies", &handler, "--relationship", relationship];
        assert_eq!(
            file_paths(&run_json(&root, &args)),
            ["src/price.js"],
            "{relationship}"
        );
    }
    for relationship in ["import-static", "import-dynamic", "workspace", "asset"] {
        let args = ["dependents", "src/price.js", "--relationship", relationship];
        assert!(
            !file_paths(&run_json(&root, &args)).contains(&handler),
            "{relationship}"
        );
    }
    // The filter narrows the first candidates; a reachable import still counts.
    let args = [
        "dependencies",
        &handler,
        "--relationship",
        "import",
        "--candidate-exclude",
        "src/price.js",
    ];
    assert_eq!(file_paths(&run_json(&root, &args)), ["src/price.js"]);
}

#[test]
fn a_module_url_is_a_resource_edge_wherever_it_stands() {
    let resource = |files: &[&str]| -> BTreeMap<String, String> {
        files
            .iter()
            .map(|file| (format!("src/{file}"), "resource".to_owned()))
            .collect()
    };
    assert_eq!(
        direct(URL, "dependents", "src/resize.worker.ts"),
        resource(&[
            "node-worker-required.ts",
            "node-worker.ts",
            "service-worker.ts",
            "shared-worker.ts",
            "worker-emitted.ts",
            "worker-queue.ts",
            "worker-stored.ts",
            "worker.ts",
        ])
    );
    assert_eq!(
        direct(URL, "dependents", "src/logo.svg"),
        resource(&[
            "asset-after-return.ts",
            "asset-bare-path.ts",
            "asset-class.ts",
            "asset-fetch.ts",
            "asset-imported-url.ts",
            "asset-query.ts",
            "asset-template.ts",
            "asset-uncalled.ts",
            "asset.ts",
            "read.ts",
        ])
    );
    assert_eq!(
        direct(URL, "dependents", "src/brand mark.svg"),
        resource(&["asset-encoded.ts"])
    );
}

#[test]
fn the_imports_of_a_worker_are_followed() {
    let report = run_json(&fixture(URL), &["dependents", "src/pixels.ts"]);
    let files = file_paths(&report);
    for file in [
        "src/resize.worker.ts",
        "src/worker.ts",
        "src/worker.test.ts",
    ] {
        assert!(files.contains(&file.to_owned()), "{file}: {files:?}");
    }
}

#[test]
fn a_url_that_names_no_visible_file_has_no_edge() {
    for file in [
        "computed-url.ts",
        "directory.ts",
        "global-url.ts",
        "missing-asset.ts",
        "missing-read.ts",
        "missing-worker-extension.ts",
        "missing-worker-stored.ts",
        "missing-worker.ts",
        "other-base.ts",
        "output.ts",
        "read-uncalled.ts",
        "remote.ts",
        "shadowed-url.ts",
        "worker-href.ts",
        "worker-namespace.ts",
        "wrapped-url.ts",
    ] {
        let edges = direct(URL, "dependencies", &format!("src/{file}"));
        assert_eq!(edges, BTreeMap::new(), "{file}");
    }
}

#[test]
fn resolve_check_fails_only_for_a_missing_worker_script() {
    let row = |specifier: &str, status: &str, resolved: Option<&str>| {
        let mut row =
            json!({ "specifier": specifier, "kind": "url", "status": status, "computed": false });
        if let Some(resolved) = resolved {
            row["resolved"] = json!(resolved);
            row["runtimeTarget"] = json!(resolved);
        }
        row
    };
    let worker = Some("src/resize.worker.ts");
    for (file, code, rows) in [
        (
            "worker.ts",
            0,
            vec![row("./resize.worker.ts", "resolved", worker)],
        ),
        (
            "worker-emitted.ts",
            0,
            vec![row("./resize.worker.js", "resolved", worker)],
        ),
        (
            "asset.ts",
            0,
            vec![row("./logo.svg", "resolved", Some("src/logo.svg"))],
        ),
        (
            "missing-worker.ts",
            1,
            vec![row("./crop.worker.ts", "unresolved", None)],
        ),
        (
            "missing-worker-stored.ts",
            0,
            vec![row("./crop.worker.ts", "unknown", None)],
        ),
        (
            "missing-worker-extension.ts",
            0,
            vec![row("./resize.worker", "unknown", None)],
        ),
        (
            "missing-asset.ts",
            0,
            vec![row("./banner.svg", "unknown", None)],
        ),
        ("computed-url.ts", 0, vec![]),
        ("global-url.ts", 0, vec![]),
        ("other-base.ts", 0, vec![]),
        ("remote.ts", 0, vec![]),
        ("shadowed-url.ts", 0, vec![]),
        (
            "worker-href.ts",
            0,
            vec![row("./crop.worker.js", "unknown", None)],
        ),
        ("wrapped-url.ts", 0, vec![]),
    ] {
        let (status, report) = resolve_check(file);
        assert_eq!(report["imports"], json!(rows), "{file}");
        assert_eq!(status, Some(code), "{file}");
    }
    let rows = |file: &str| {
        let (_, report) = resolve_check(file);
        let rows = report["imports"].as_array().expect("imports").clone();
        rows.into_iter()
            .filter(|row| row["kind"] == "url")
            .collect::<Vec<_>>()
    };
    assert_eq!(rows("output.ts"), [row("./report.json", "unknown", None)]);
    assert_eq!(
        rows("worker-namespace.ts"),
        [row("./crop.worker.js", "unknown", None)]
    );
    assert_eq!(rows("directory.ts"), Vec::<Value>::new());
    for file in ["read.ts", "missing-read.ts"] {
        assert_eq!(rows(file), Vec::<Value>::new(), "{file}");
        assert_eq!(resolve_check(file).0, Some(0), "{file}");
    }
}

#[test]
fn resolve_check_prints_an_unknown_url_as_unknown() {
    let root = fixture(URL);
    let root = root.to_str().expect("utf8 root");
    let args = |format| {
        vec![
            "resolve-check",
            "src/missing-asset.ts",
            "src/missing-worker.ts",
            "--root",
            root,
            "--format",
            format,
        ]
    };
    let human = String::from_utf8(run(&args("human")).stdout).expect("utf8");
    assert_eq!(
        human,
        "src/missing-asset.ts\n  unknown  ./banner.svg\n\n\
         src/missing-worker.ts\n  MISSING  ./crop.worker.ts\n"
    );
    let markdown = String::from_utf8(run(&args("md")).stdout).expect("utf8");
    assert_eq!(
        markdown,
        "## src/missing-asset.ts\n- unknown: `./banner.svg`\n\n\
         ## src/missing-worker.ts\n- **MISSING:** `./crop.worker.ts`\n"
    );
}

#[test]
fn a_test_plan_selects_the_tests_behind_both_references() {
    let selected = |root: &str, changed: &str| {
        let plan = run_json(
            &fixture(root),
            &[
                "tests",
                "plan",
                "vitest",
                "--full-suite-threshold=off",
                "--changed-file",
                changed,
            ],
        );
        let tests = plan["selected_tests"]
            .as_array()
            .expect("selected tests")
            .clone();
        tests
            .into_iter()
            .map(|test| {
                (
                    test["test_file"].as_str().expect("test file").to_owned(),
                    test["confidence"].as_str().expect("confidence").to_owned(),
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(
        selected(REQUIRE, "src/price.js"),
        [
            ("src/case.test.js".to_owned(), "medium".to_owned()),
            ("src/hook.test.js".to_owned(), "medium".to_owned()),
        ]
    );
    assert_eq!(
        selected(URL, "src/resize.worker.ts"),
        [("src/worker.test.ts".to_owned(), "high".to_owned())]
    );
}

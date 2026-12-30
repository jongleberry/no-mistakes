//! Commands of the import graph over a project that keeps JSX in `.js`, `.mjs`
//! and `.cjs` files.

use serde_json::{json, Value};
use std::path::PathBuf;
use std::process::Command;

fn run(project: &str, args: &[&str]) -> (Option<i32>, Value, String) {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases")
            .join(project)
            .join("fixture"),
    );
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(args)
        .args(["--root", root.to_str().unwrap(), "--json"])
        .output()
        .unwrap();
    (
        output.status.code(),
        serde_json::from_slice(&output.stdout).unwrap_or_default(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

#[track_caller]
fn graph(args: &[&str]) -> Value {
    let (code, report, stderr) = run("codebase-analysis/js-jsx", args);
    assert_eq!(code, Some(0), "{stderr}");
    report
}

#[track_caller]
fn paths(rows: &Value, field: &str) -> Vec<String> {
    let mut paths: Vec<_> = rows
        .as_array()
        .unwrap_or_else(|| panic!("no rows in {rows}"))
        .iter()
        .map(|row| row[field].as_str().unwrap().to_string())
        .collect();
    paths.sort();
    paths
}

#[test]
fn the_import_graph_follows_js_files_with_jsx() {
    let dependencies = graph(&["dependencies", "src/Page.mjs"]);
    assert_eq!(
        paths(&dependencies["files"], "path"),
        ["src/Card.js", "src/compare.js"]
    );
    let dependents = graph(&["dependents", "src/compare.js"]);
    assert_eq!(
        paths(&dependents["files"], "path"),
        [
            "src/Card.js",
            "src/Legacy.cjs",
            "src/Page.mjs",
            "test/page.test.js"
        ]
    );
    let importers = graph(&["importers", "src/Card.js"]);
    assert_eq!(
        importers["directImporters"],
        json!(["src/Legacy.cjs", "src/Page.mjs"])
    );
}

/// The changed file is reached only through two files with JSX.
#[test]
fn a_test_plan_reaches_a_test_through_js_files_with_jsx() {
    let plan = graph(&[
        "tests",
        "plan",
        "vitest",
        "--full-suite-threshold=off",
        "--changed-file",
        "src/compare.js",
    ]);
    assert_eq!(
        paths(&plan["selected_tests"], "test_file"),
        ["test/page.test.js"]
    );
    assert_eq!(plan["fallback_triggered"], false);
}

#[test]
fn symbols_of_js_files_are_read_with_jsx_or_flow_generics() {
    for (file, name) in [("src/Card.js", "Card"), ("src/flow.js", "same")] {
        let symbols = graph(&["symbols", file]);
        assert_eq!(symbols["files"][0]["exports"][0]["name"], name);
        let exports = graph(&["exports-of", file]);
        assert_eq!(exports["exports"][0]["name"], name);
    }
}

/// `src/ItemCard.js` is the only production importer of `price`, and it exports a
/// second `Card`.
#[test]
fn check_reads_exports_and_importers_in_js_files_with_jsx() {
    let (code, check, stderr) = run("rules/js-jsx-importer", &["check"]);
    assert_eq!(code, Some(1), "{stderr}");
    assert_eq!(check["incomplete"], json!(null));
    assert_eq!(check["rules"], json!([]));
    assert_eq!(paths(&check["codebase"], "rule"), ["unique-exports"]);
    assert_eq!(paths(&check["codebase"], "file"), ["src/ItemCard.js"]);
}

/// One file under the selector roots, one that a route reaches elsewhere, and a
/// text locator that needs both.
#[test]
fn playwright_links_text_and_selectors_in_js_files_with_jsx() {
    let project = "nextjs-fetches/js-jsx-text";
    let (code, edges, stderr) = run(project, &["playwright", "edges"]);
    assert_eq!(code, Some(0), "{stderr}");
    let text = edges["edges"].as_array().unwrap().iter();
    let text: Vec<_> = text.filter(|edge| edge["kind"] == "locatorText").collect();
    assert_eq!(text.len(), 1, "{edges:#}");
    assert_eq!(text[0]["appFile"], "app/menu/Save.js");

    let (_, check, stderr) = run(project, &["playwright", "check"]);
    assert_eq!(check["summary"]["totalSelectors"], 1, "{stderr}");

    let (code, check, stderr) = run(project, &["check"]);
    assert_eq!(code, Some(1), "{stderr}");
    assert_eq!(check["incomplete"], json!(null));
    assert_eq!(
        paths(&check["rules"], "rule"),
        ["playwright-coverage", "playwright-prefer-test-id-locators"]
    );
}

/// Leaving the file out would drop the text links behind it without a word.
#[test]
fn playwright_stops_at_a_file_that_a_text_locator_needs_and_cannot_read() {
    for command in ["check", "edges", "tests"] {
        let (code, report, stderr) = run(
            "nextjs-fetches/js-jsx-text-unread",
            &["playwright", command],
        );
        assert_eq!(code, Some(2), "{command}");
        assert_eq!(report, json!(null));
        assert!(stderr.contains("ui/Header.js"), "{stderr}");
    }

    let (code, check, _) = run("nextjs-fetches/js-jsx-text-unread", &["check"]);
    assert_eq!(code, Some(1));
    assert_eq!(check["rules"], json!([]));
    let incomplete = check["incomplete"][0].to_string();
    assert!(incomplete.contains("ui/Header.js"), "{incomplete}");
}

#[test]
fn jsdoc_type_reads_match_typescript_across_templates_and_star_cycles() {
    for extension in ["js", "ts"] {
        let project = format!("codebase-analysis/jsdoc-imports/parsed/{extension}");
        let query = |args: &[&str]| {
            let (code, report, stderr) = run(&project, args);
            let dead = args[0] == "dead-exports" && args[1] == "hues.ts";
            assert_eq!(code, Some(i32::from(dead)), "{args:?}: {stderr} {report}");
            assert_ne!(report["partial"], true, "{report}");
            report
        };
        let reader = format!("tint.{extension}");
        for (file, name, importer) in [
            ("hues.ts", "Dawn", Some(reader.as_str())),
            ("hues.ts", "Luma", Some(reader.as_str())),
            ("hues.ts", "Dusk", None),
            ("evening.ts", "Dusk", Some(reader.as_str())),
            ("sparks.ts", "ember", Some("span.ts")),
            ("span.ts", "flint", Some("arch.ts")),
        ] {
            let dead = query(&["dead-exports", file]);
            let exports = query(&["exports-of", file]);
            let lookup = |rows: &Value| {
                rows.as_array()
                    .unwrap()
                    .iter()
                    .find(|r| r["name"] == name)
                    .unwrap()
                    .clone()
            };
            assert_eq!(
                lookup(&dead["results"])["referenced"],
                importer.is_some(),
                "{dead}"
            );
            assert_eq!(
                lookup(&exports["exports"])["importers"],
                json!(importer.as_slice()),
                "{exports}"
            );
        }

        // Without the symbol edge hearth is reachable only at depth three,
        // via the barrel file. The nearer flint shadows the original.
        for (symbol, consumer, depth, expected) in [
            ("hues.ts#Dawn", "tint", "1", true),
            ("hues.ts#Dusk", "tint", "1", false),
            ("sparks.ts#ember", "hearth", "2", true),
            ("sparks.ts#flint", "hearth", "2", false),
            ("span.ts#flint", "hearth", "2", true),
        ] {
            let report = query(&["dependents", symbol, "--symbols", "--depth", depth]);
            assert_eq!(report["diagnostics"], json!([]), "{report}");
            let path = format!("{consumer}.{extension}");
            let found = report["files"].as_array().unwrap().iter().any(|row| {
                row["path"] == path
                    && row["via"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|kind| kind == "type-import")
            });
            assert_eq!(found, expected, "{report}");
        }
    }
}

#[test]
fn jsdoc_type_reads_preserve_closure_callbacks_without_gaps() {
    let project = "codebase-analysis/jsdoc-imports/closure";
    for (file, reader, names) in [
        ("e", "re", &["Usede"][..]),
        ("f", "rf", &["Usedf"]),
        ("g", "rg", &["Usedg"]),
        (
            "tones",
            "callbacks",
            &[
                "Ink", "Wash", "Brush", "Paper", "Edge", "Shade", "Blend", "Mist", "Pool",
            ],
        ),
        ("unrelated", "", &[]),
    ] {
        let source = format!("src/{file}.ts");
        let (code, dead, stderr) = run(project, &["dead-exports", &source]);
        let has_dead = matches!(file, "tones" | "unrelated");
        assert_eq!(code, Some(i32::from(has_dead)), "{stderr} {dead}");
        assert_eq!(dead["partial"], false, "{dead}");
        assert_eq!(dead["incompleteFiles"], json!([]), "{dead}");
        let rows = dead["results"].as_array().unwrap();
        assert_eq!(rows.len(), names.len() + usize::from(has_dead));
        for row in rows {
            let name = row["name"].as_str().unwrap();
            let used = names.contains(&name);
            assert_eq!(row["referenced"], used, "{row}");
            assert_eq!(row["importerCount"], usize::from(used), "{row}");
            let symbol = format!("{source}#{name}");
            let (code, deps, stderr) = run(project, &["dependents", &symbol, "--symbols"]);
            assert_eq!(code, Some(0), "{stderr} {deps}");
            assert_eq!(deps["diagnostics"], json!([]), "{deps}");
            let expected = if used {
                json!([{"path":format!("src/{reader}.js"),"depth":1,"via":["type-import"]}])
            } else {
                json!([])
            };
            assert_eq!(deps["files"], expected, "{deps}");
        }
    }
}

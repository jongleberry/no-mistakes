//! `new URL("file", import.meta.url)` whose path does not start with `./` or `../`.
//! `resolve-check` and the dependency graph must name the same file for it.

use super::common::{file_paths, fixture, run, run_json};
use serde_json::{json, Value};

const ROOT: &str = "module-url-specifiers";

/// Each file, its path, the status and the file that the path names.
const FORMS: &[(&str, &str, &str, Option<&str>)] = &[
    (
        "src/alias.ts",
        "@/workers/resize.worker.ts",
        "resolved",
        Some("src/workers/resize.worker.ts"),
    ),
    (
        "src/alias-emitted.ts",
        "@/workers/resize.worker.js",
        "resolved",
        Some("src/workers/resize.worker.ts"),
    ),
    // The folder `src/encoder` does not hide the alias `encoder`.
    (
        "src/alias-exact.ts",
        "encoder",
        "resolved",
        Some("src/workers/encode.worker.ts"),
    ),
    (
        "src/alias-stored.ts",
        "@/workers/resize.worker.ts",
        "resolved",
        Some("src/workers/resize.worker.ts"),
    ),
    (
        "src/alias-asset.ts",
        "@/logo.svg",
        "resolved",
        Some("src/logo.svg"),
    ),
    (
        "legacy/src/pages/base-url.ts",
        "jobs/crop.worker.ts",
        "resolved",
        Some("legacy/src/jobs/crop.worker.ts"),
    ),
    (
        "src/package-export.ts",
        "@gallery/codec/worker",
        "resolved",
        Some("packages/codec/src/codec.worker.ts"),
    ),
    (
        "src/package-file.ts",
        "@gallery/plain/src/plain.worker.js",
        "resolved",
        Some("packages/plain/src/plain.worker.js"),
    ),
    (
        "src/package-condition.ts",
        "@gallery/filters/blur",
        "resolved",
        Some("packages/filters/src/blur.worker.ts"),
    ),
    (
        "src/package-wildcard.ts",
        "@gallery/filters/workers/sharpen",
        "resolved",
        Some("packages/filters/src/workers/sharpen.worker.ts"),
    ),
    // The alias `*` matches, but has no file, so the package is next.
    (
        "catch-all/src/package-worker.ts",
        "@gallery/codec/worker",
        "resolved",
        Some("packages/codec/src/codec.worker.ts"),
    ),
    (
        "src/beside.ts",
        "beside.worker.js",
        "resolved",
        Some("src/beside.worker.js"),
    ),
    // The alias `shared/*` names another file, but a URL is relative first.
    (
        "src/beside-first.ts",
        "shared/score.worker.ts",
        "resolved",
        Some("src/shared/score.worker.ts"),
    ),
    // Neither an extension nor an index file is guessed.
    (
        "src/alias-extension.ts",
        "@/workers/resize.worker",
        "unknown",
        None,
    ),
    ("src/alias-folder.ts", "@/workers", "unknown", None),
    (
        "src/alias-missing.ts",
        "@/workers/gone.worker.ts",
        "unknown",
        None,
    ),
    ("src/bare-missing.ts", "gone.worker.ts", "unknown", None),
    // The package does not export this file.
    (
        "src/package-closed.ts",
        "@gallery/codec/src/private.worker.ts",
        "unknown",
        None,
    ),
    // `node_modules` is not part of the project.
    (
        "src/package-installed.ts",
        "image-editor/esm/editor.worker.js",
        "unknown",
        None,
    ),
    (
        "src/relative-missing.ts",
        "./gone.worker.ts",
        "unresolved",
        None,
    ),
];

#[test]
fn resolve_check_resolves_a_worker_url_as_a_bundler_does() {
    let root = fixture(ROOT);
    for (file, specifier, status, target) in FORMS {
        let output = run(&[
            "resolve-check",
            file,
            "--root",
            root.to_str().expect("utf8 root"),
            "--format",
            "json",
        ]);
        let report: Value = serde_json::from_slice(&output.stdout).expect("resolve-check JSON");
        let mut row =
            json!({ "specifier": specifier, "kind": "url", "status": status, "computed": false });
        if let Some(target) = target {
            row["resolved"] = json!(target);
            row["runtimeTarget"] = json!(target);
        }
        assert_eq!(report["imports"], json!([row]), "{file}");
        let failed = *status == "unresolved";
        assert_eq!(output.status.code(), Some(i32::from(failed)), "{file}");
        assert_eq!(report["allResolve"], json!(!failed), "{file}");
    }
}

#[test]
fn the_graph_links_the_file_that_resolve_check_names() {
    let root = fixture(ROOT);
    for (file, _, _, target) in FORMS {
        let report = run_json(&root, &["dependencies", file, "--depth", "1"]);
        let expected: Vec<Value> = target
            .iter()
            .map(|target| json!({ "path": target, "depth": 1, "via": ["resource"] }))
            .collect();
        assert_eq!(report["files"], json!(expected), "{file}");
    }
}

#[test]
fn a_change_behind_an_aliased_worker_selects_its_test() {
    let root = fixture(ROOT);
    let report = run_json(&root, &["dependents", "src/pixels.ts"]);
    assert!(
        file_paths(&report).contains(&"src/alias.test.ts".to_owned()),
        "{report}"
    );
    let args = ["tests", "plan", "vitest", "--changed-file", "src/pixels.ts"];
    assert_eq!(selected(&run_json(&root, &args)), ["src/alias.test.ts"]);
}

/// `resolve-check` names the file that runs. The graph also links its source, so a
/// change to either one selects the test.
#[test]
fn a_built_worker_and_its_source_are_both_linked() {
    let root = fixture(ROOT);
    for (name, worker) in [
        ("alias-built", "src/workers/blend.worker"),
        ("package-built", "packages/plain/src/grain.worker"),
    ] {
        let (file, test) = (format!("src/{name}.ts"), format!("src/{name}.test.ts"));
        let both = [format!("{worker}.js"), format!("{worker}.ts")];
        let report = run_json(&root, &["resolve-check", &file]);
        assert_eq!(report["imports"][0]["resolved"], both[0], "{report}");
        let report = run_json(&root, &["dependencies", &file, "--depth", "1"]);
        assert_eq!(file_paths(&report), both, "{report}");
        for changed in &both {
            let args = ["tests", "plan", "vitest", "--changed-file", changed];
            let plan = run_json(&root, &args);
            assert_eq!(selected(&plan), [test.as_str()], "{changed}: {plan}");
        }
    }
}

#[test]
fn a_deleted_worker_behind_an_alias_selects_its_test() {
    let root = fixture(ROOT);
    let diff = root.join("deleted-worker.diff");
    let args = ["tests", "plan", "--diff", diff.to_str().expect("utf8 path")];
    let plan = run_json(&root, &args);
    assert_eq!(selected(&plan), ["src/alias-deleted.test.ts"], "{plan}");
}

fn selected(plan: &Value) -> Vec<&str> {
    let tests = plan["selected_tests"].as_array().expect("selected tests");
    let files = tests.iter().map(|test| test["test_file"].as_str());
    files.map(|file| file.expect("test file")).collect()
}

#[test]
fn node_launches_only_link_scripts_beside_the_module() {
    let root = fixture("launch-scope");
    let report = run_json(&root, &["dependencies", "run.test.mts", "--depth", "1"]);
    assert_eq!(
        file_paths(&report),
        ["direct.mts", "first.mts", "late.mts"],
        "{report}"
    );
}

#[test]
fn node_launches_report_module_relative_urls_even_when_an_alias_matches() {
    let report = run_json(&fixture("launch-scope"), &["resolve-check", "run.test.mts"]);
    let mut rows: Vec<_> = report["imports"]
        .as_array()
        .expect("imports array")
        .iter()
        .filter(|row| row["kind"] == "url")
        .map(|row| {
            (
                row["specifier"].as_str().expect("specifier"),
                row["status"].as_str().expect("status"),
            )
        })
        .collect();
    rows.sort_unstable();
    assert_eq!(
        rows,
        [
            ("./direct.mts", "resolved"),
            ("./first.mts", "resolved"),
            ("./late.mts", "resolved"),
            ("./missing.mts", "unknown"),
        ]
    );
}

#[test]
fn node_launches_follow_nested_commonjs_constants() {
    let root = fixture("launch-scope");
    let report = run_json(&root, &["dependencies", "nested.test.cjs", "--depth", "1"]);
    assert_eq!(file_paths(&report), ["late.mts"], "{report}");
}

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
    let plan = run_json(
        &root,
        &["tests", "plan", "vitest", "--changed-file", "src/pixels.ts"],
    );
    assert_eq!(
        plan["selected_tests"][0]["test_file"], "src/alias.test.ts",
        "{plan}"
    );
}

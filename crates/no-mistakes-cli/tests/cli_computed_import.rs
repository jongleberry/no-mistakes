use crate::gitignore_fixture;
use serde_json::{json, Value};
use std::process::Command;

fn dead_exports(folder: &str, file: &str) -> Value {
    query(folder, &["dead-exports", file])
}

fn query(folder: &str, args: &[&str]) -> Value {
    let fixture =
        gitignore_fixture::materialize_saved(&format!("../importers/computed-import/{folder}"));
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .current_dir(fixture.path())
        .args(args)
        .args(["--root", ".", "--json"])
        .output()
        .unwrap();
    serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&output.stderr)))
}

#[test]
fn a_computed_load_that_may_name_the_file_marks_the_query_partial() {
    for (folder, file, importer) in [
        ("template", "src/pages/orders.tsx", "src/router.ts"),
        ("require", "src/pages/orders.ts", "src/loader.cjs"),
        ("constant", "src/reports.ts", "src/start.ts"),
    ] {
        let report = dead_exports(folder, file);
        assert_eq!(report["partial"], true, "{folder}: {report}");
        assert_eq!(report["incompleteFiles"][0]["file"], importer, "{folder}");
        assert_eq!(report["incompleteFiles"][0]["reason"], "computed-import");
    }
}

#[test]
fn an_unreadable_glob_is_named_as_one() {
    // `**/*.ts` and an extglob may match; only the first may match `.ts` files.
    for (file, importer) in [
        ("src/money.ts", "src/every-module.ts"),
        ("src/pages/orders.tsx", "src/router.ts"),
    ] {
        let report = dead_exports("glob", file);
        assert_eq!(report["partial"], true, "{file}: {report}");
        let incomplete = report["incompleteFiles"].as_array().unwrap();
        assert_eq!(incomplete.len(), 1, "{file}: {report}");
        assert_eq!(incomplete[0]["file"], importer, "{file}");
        assert_eq!(incomplete[0]["reason"], "computed-import");
        let message = incomplete[0]["message"].as_str().unwrap();
        assert!(message.contains("import.meta.glob"), "{message}");
    }
}

#[test]
fn a_glob_for_another_extension_leaves_the_file_certain() {
    let report = dead_exports("glob-other-extension", "src/money.ts");
    assert_eq!(report["partial"], false, "{report}");
    assert_eq!(report["incompleteFiles"], json!([]));
}

/// The commands that report what a reverse scan could not read.
const REVERSE_QUERIES: [&[&str]; 5] = [
    &["dead-exports", "src/money.ts"],
    &["exports-of", "src/money.ts"],
    &["importers", "src/money.ts"],
    &["importers", "src/money.ts", "--tests"],
    &["call-sites", "src/money.ts", "toCents"],
];

#[test]
fn a_glob_with_an_unknown_alias_is_reported_by_every_reverse_query() {
    // The exclusion `!~private/*.ts` is unknown, so any `.ts` file may be left out.
    for args in REVERSE_QUERIES {
        let report = query("glob-alias", args);
        assert_eq!(report["partial"], true, "{args:?}: {report}");
        let incomplete = report["incompleteFiles"].as_array().unwrap();
        assert_eq!(incomplete.len(), 1, "{args:?}: {report}");
        assert_eq!(incomplete[0]["file"], "src/modules.ts", "{args:?}");
        assert_eq!(incomplete[0]["reason"], "unresolved-glob", "{args:?}");
    }
    let report = dead_exports("glob-alias", "src/pages/orders.tsx");
    let incomplete = report["incompleteFiles"].as_array().unwrap();
    assert_eq!(incomplete.len(), 1, "{report}");
    assert_eq!(incomplete[0]["file"], "src/router.ts");
}

#[test]
fn an_unknown_alias_for_other_extensions_leaves_every_query_certain() {
    for args in REVERSE_QUERIES {
        let report = query("glob-alias-assets", args);
        assert_eq!(report["partial"], false, "{args:?}: {report}");
        assert_eq!(report["incompleteFiles"], json!([]), "{args:?}");
    }
    let report = dead_exports("glob-alias-assets", "src/money.ts");
    assert_eq!(report["anyDead"], true);
}

#[test]
fn a_known_alias_is_judged_by_the_extension_of_its_target() {
    // Both globs have an unknown exclusion. `@modules/*.js` names `.ts` files, and
    // `@icons/*` names only `.svg` files, so it is the clean twin.
    let report = dead_exports("glob-alias-extension", "src/money.ts");
    assert_eq!(report["partial"], true, "{report}");
    let incomplete = report["incompleteFiles"].as_array().unwrap();
    assert_eq!(incomplete.len(), 1, "{report}");
    assert_eq!(incomplete[0]["file"], "src/modules.ts");
    assert_eq!(incomplete[0]["reason"], "unresolved-glob");
}

#[test]
fn a_workspace_with_both_gaps_is_partial_for_each_language() {
    // The glob can only hide a use of the TypeScript file, and the Rust include only
    // one of the Rust file, so each report names its own gap.
    for (file, name, gap, reason) in [
        (
            "src/money.ts",
            "toCents",
            "src/modules.ts",
            "unresolved-glob",
        ),
        (
            "crates/host/src/helper.rs",
            "assist",
            "crates/host/src/lib.rs",
            "unread-include",
        ),
    ] {
        for args in [&["dead-exports", file][..], &["call-sites", file, name]] {
            let report = query("glob-and-include", args);
            assert_eq!(report["partial"], true, "{args:?}: {report}");
            let incomplete = report["incompleteFiles"].as_array().unwrap();
            assert_eq!(incomplete.len(), 1, "{args:?}: {report}");
            assert_eq!(incomplete[0]["file"], gap, "{args:?}");
            assert_eq!(incomplete[0]["reason"], reason, "{args:?}");
        }
    }
}

#[test]
fn a_template_under_another_folder_leaves_the_file_certain() {
    let report = dead_exports("template", "src/money.ts");
    assert_eq!(report["partial"], false, "{report}");
    assert_eq!(report["incompleteFiles"], json!([]));
    assert_eq!(report["anyDead"], true);
}

#[test]
fn traversal_explains_computed_imports_once_and_keeps_each_diagnostic() {
    let fixture = gitignore_fixture::materialize_saved("../importers/computed-import/grouped");
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .current_dir(fixture.path())
        .args(["dependents", "entry.mjs", "--root", ".", "--format", "json"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert_eq!(stderr.matches("This traversal is partial").count(), 1);
    assert!(stderr.contains("\n  one.mjs\n  two.mjs\n"), "{stderr}");
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    let diagnostics = report["diagnostics"].as_array().unwrap();
    assert_eq!(diagnostics.len(), 2);
    for (row, file) in diagnostics.iter().zip(["one.mjs", "two.mjs"]) {
        assert_eq!(row["kind"], "computed-import");
        assert_eq!(row["file"], file);
    }
}

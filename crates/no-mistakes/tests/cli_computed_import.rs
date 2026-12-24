use crate::gitignore_fixture;
use serde_json::{json, Value};
use std::process::Command;

fn dead_exports(folder: &str, file: &str) -> Value {
    let fixture =
        gitignore_fixture::materialize_saved(&format!("../importers/computed-import/{folder}"));
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .current_dir(fixture.path())
        .args(["dead-exports", file, "--root", ".", "--json"])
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

#[test]
fn a_template_under_another_folder_leaves_the_file_certain() {
    let report = dead_exports("template", "src/money.ts");
    assert_eq!(report["partial"], false, "{report}");
    assert_eq!(report["incompleteFiles"], json!([]));
    assert_eq!(report["anyDead"], true);
}

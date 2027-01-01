use crate::gitignore_fixture;
use serde_json::{json, Value};
use std::ffi::OsStr;
use std::process::Command;

#[test]
fn computed_created_require_marks_reverse_query_incomplete() {
    let fixture = gitignore_fixture::materialize_saved("../importers/computed-created-require");
    let query = |tests: bool| {
        let mut command = fixture_command(env!("CARGO_BIN_EXE_no-mistakes"));
        command.current_dir(fixture.path()).args([
            "importers",
            "app/target.mts",
            "--root",
            ".",
            "--json",
        ]);
        if tests {
            command.arg("--tests");
        }
        let output = command.output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    let plain = query(false);
    assert_eq!(plain["directImporters"], json!(["app/literal.mts"]));
    assert_eq!(plain["partial"], true);
    assert_eq!(
        plain["incompleteFiles"].as_array().unwrap().as_slice(),
        ["app/computed.mts", "app/lookup.mts"].map(|file| json!({
            "file": file,
            "reason": "computed-created-require",
            "message": "Reverse results may omit a createRequire target because the specifier is computed or the loader base is unknown"
        }))
    );
    let mut with_tests = query(true);
    assert!(with_tests
        .as_object_mut()
        .unwrap()
        .remove("testImpact")
        .is_some());
    assert_eq!(plain, with_tests);
    insta::assert_snapshot!(
        "computed_created_require_importers",
        serde_json::to_string_pretty(&plain).unwrap()
    );
}

fn fixture_command(program: impl AsRef<OsStr>) -> Command {
    let mut command = Command::new(program);
    command
        .env_remove("GIT_DIR")
        .env_remove("GIT_COMMON_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .env_remove("GIT_OBJECT_DIRECTORY")
        .env_remove("GIT_ALTERNATE_OBJECT_DIRECTORIES")
        .env_remove("GIT_PREFIX")
        .env_remove("GIT_NAMESPACE");
    command
}

#[test]
fn created_loader_resolves_json_from_its_base_and_keeps_manifest_readers() {
    let root =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/napi/json-created");
    let query = |args: &[&str]| {
        let output = fixture_command(env!("CARGO_BIN_EXE_no-mistakes"))
            .args(args)
            .args(["--json", "--lock-timeout", "0"])
            .arg("--root")
            .arg(&root)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    let field = query(&["dependencies", "field.js", "--relationship", "asset"]);
    assert_eq!(field["files"][0]["path"], "data.json");
    let deferred = query(&["dependencies", "deferred.js"]);
    assert_eq!(deferred["files"][0]["via"], json!(["conditional-require"]));
    let other = query(&["dependencies", "url.js"]);
    assert_eq!(
        query(&["dependencies", "directory.js"])["files"],
        other["files"]
    );
    assert_eq!(
        other["files"],
        json!([{"path":std::path::Path::new("other").join("package.json"),"depth":1,"via":["asset"],"roles":["runtime"]}])
    );
    let reverse = query(&["importers", "read.js"]);
    assert_eq!(reverse["incompleteFiles"][1]["file"], "unknown.js");
    assert_eq!(
        reverse["incompleteFiles"][1]["reason"],
        "computed-created-require"
    );
    for runner in ["vitest", "jest"] {
        let plan = query(&[
            "tests",
            "plan",
            "--full-suite-threshold=off",
            runner,
            "--changed-file",
            "package.json",
        ]);
        assert_eq!(plan["selected_tests"][0]["test_file"], "read.test.ts");
        assert_eq!(plan["fallback_triggered"], false);
    }
}

#[test]
fn created_loader_reports_source_specifiers_for_different_base() {
    let root =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/napi/json-created");
    let run = |args: &[&str], code| {
        let output = fixture_command(env!("CARGO_BIN_EXE_no-mistakes"))
            .args(args)
            .args(["--format", "json", "--lock-timeout", "0", "--root"])
            .arg(&root)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(code), "{output:?}");
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    let report = run(&["resolve-check", "missing.js", "url.js"], 1);
    let missing = &report["results"][0];
    assert_eq!(missing["unresolved"], json!(["./absent.json"]));
    assert_eq!(missing["imports"][1]["specifier"], "./absent.json");
    let existing = &report["results"][1]["imports"][1];
    assert_eq!(existing["specifier"], "./package.json");
    assert_eq!(existing["resolved"], "other/package.json");
    assert!(existing.get("compilerTarget").is_none());
    assert_eq!(existing["runtimeTarget"], "other/package.json");
    let usages = run(&["import-usages", "--filter", "url.js"], 0);
    assert_eq!(
        usages["files"][0]["imports"][1]["specifier"],
        "./package.json"
    );
}

#[test]
fn computed_loads_warn_under_workspace_route_import_and_create_require() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/importers/cedar-filters");
    let query = |args: &[&str]| {
        let output = fixture_command(env!("CARGO_BIN_EXE_no-mistakes"))
            .args(args)
            .args(["--json", "--lock-timeout", "0", "--root"])
            .arg(&root)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    let ws = query(&[
        "dependencies",
        "packages/harbor/dynamic.ts",
        "--relationship",
        "workspace",
    ]);
    assert_eq!(ws["diagnostics"][0]["kind"], "computed-import");
    assert_eq!(ws["diagnostics"][0]["file"], "packages/harbor/dynamic.ts");
    let route = query(&[
        "dependents",
        "packages/lantern/index.ts",
        "--relationship",
        "route-import",
    ]);
    assert_eq!(route["diagnostics"][0]["kind"], "computed-import");
    assert_eq!(
        route["diagnostics"][0]["file"],
        "packages/harbor/dynamic.ts"
    );
    let created = query(&[
        "dependencies",
        "packages/harbor/created.mts",
        "--relationship",
        "import-require",
    ]);
    assert_eq!(created["diagnostics"][0]["kind"], "computed-import");
    assert_eq!(
        created["diagnostics"][0]["file"],
        "packages/harbor/created.mts"
    );
    assert!(created["diagnostics"][0].get("line").is_none());
    let silent = query(&[
        "dependencies",
        "packages/harbor/require.cjs",
        "--relationship",
        "route-import",
    ]);
    assert_eq!(silent["diagnostics"], json!([]));
}

#[test]
fn actual_helpers_and_created_loaders_agree_across_queries() {
    let root = crate::common::fixture("actual-loader-plan");
    let query = |args: &[&str]| {
        let output = fixture_command(env!("CARGO_BIN_EXE_no-mistakes"))
            .args(args)
            .arg("--root")
            .arg(&root)
            .args(["--format", "json"])
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    let files = |rows: &Value, key: &str| {
        rows.as_array()
            .unwrap()
            .iter()
            .map(|row| row[key].clone())
            .collect::<Vec<_>>()
    };
    let expected = json!([
        "test/actual.test.ts",
        "test/alias.test.ts",
        "test/filename.test.ts",
        "test/globals.test.ts",
        "test/inline.test.ts",
        "test/jest.test.ts",
        "test/meta.test.ts",
        "test/named.test.ts",
        "test/plain.test.ts",
        "test/rebased.test.ts",
        "test/renamed.test.ts"
    ]);
    let plan = query(&[
        "tests",
        "plan",
        "vitest",
        "--full-suite-threshold=off",
        "--changed-file",
        "src/m.ts",
    ]);
    assert_eq!(plan["fallback_triggered"], false, "{plan}");
    assert_eq!(
        json!(files(&plan["selected_tests"], "test_file")),
        expected,
        "{plan}"
    );
    for target in ["src/m.ts", "src/m.ts#other"] {
        let graph = query(&["dependents", target]);
        assert_eq!(json!(files(&graph["files"], "path")), expected, "{graph}");
    }
    let unused = query(&["dependents", "src/m.ts#unused"]);
    let paths = files(&unused["files"], "path");
    for file in ["alias", "inline", "named"] {
        assert!(
            !paths.contains(&json!(format!("test/{file}.test.ts"))),
            "{unused}"
        );
    }
    let importers = query(&["importers", "src/m.ts"]);
    assert_eq!(importers["directImporters"], expected, "{importers}");
    assert_eq!(importers["partial"], true, "{importers}");
    assert_eq!(
        importers["incompleteFiles"][0]["file"],
        "test/unknown.test.ts"
    );
    for target in ["test/m.ts", "test/m.ts#other"] {
        assert_eq!(query(&["dependents", target])["files"], json!([]));
    }
}

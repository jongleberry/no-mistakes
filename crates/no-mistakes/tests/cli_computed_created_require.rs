// no-mistakes-disable-file test-correspondence: exercises the compiled CLI against a saved workspace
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
        plain["incompleteFiles"],
        json!([{
            "file": "app/computed.mts",
            "reason": "computed-created-require",
            "message": "A created require loads a computed specifier; reverse results may omit its target"
        }])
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

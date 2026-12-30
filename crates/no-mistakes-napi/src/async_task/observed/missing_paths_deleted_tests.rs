//! Earlier Git deletions warn and answer for the rest while typos reject.

use super::execute_json;
use napi::bindgen_prelude::Buffer;
use no_mistakes::test_support::materialize_missing_paths_fixture;
use serde_json::{json, Value};

type Api = fn(Value) -> napi::Result<String>;

/// Runs `api` like the task of every JSON binding does.
fn call(api: Api, options: Value) -> Result<Value, String> {
    let options = Buffer::from(options.to_string().into_bytes());
    match execute_json(&options, api, false) {
        Ok(output) => Ok(serde_json::from_slice(output.as_ref()).unwrap()),
        Err(error) => Err(error.reason.to_string()),
    }
}

#[test]
fn earlier_deletion_warns_and_answers_for_the_rest_while_typos_reject() {
    let fixture = materialize_missing_paths_fixture();
    let root = fixture.path();
    std::fs::remove_file(root.join("src/deleted_earlier.ts")).unwrap();
    no_mistakes::test_support::git_commit_all(root, "delete earlier");
    let expected = "not on disk; deleted in an earlier commit";
    for (api, keep) in [
        (crate::dependents_json_impl as Api, "src/b.ts"),
        (crate::dependencies_json_impl, "src/b.ts"),
        (crate::related_json_impl, "src/b.ts"),
    ] {
        let out = call(
            api,
            json!({ "root": root, "files": [keep, "src/deleted_earlier.ts"] }),
        )
        .unwrap();
        assert!(out["diagnostics"].as_array().is_some_and(|items| {
            items.iter().any(|item| {
                item["kind"] == "deleted-entrypoint"
                    && item["file"] == "src/deleted_earlier.ts"
                    && item["detail"] == expected
            })
        }));
        let err = call(
            api,
            json!({ "root": root, "files": [keep, "src/deleted_earlier.ts", "scr/b.ts"] }),
        )
        .unwrap_err();
        assert_eq!(err, "not a file: scr/b.ts");
    }
    let usages = call(
        crate::import_usages_json_impl,
        json!({ "root": root, "files": ["src/a.ts", "src/deleted_earlier.ts"] }),
    )
    .unwrap();
    assert!(usages["files"]
        .as_array()
        .is_some_and(|files| files.iter().any(|f| f["path"] == "src/a.ts")));
    assert_eq!(
        usages["warnings"],
        json!([{ "path": "src/deleted_earlier.ts", "message": expected }])
    );
    let batch = call(
        crate::analyze_project::analyze_project_value_impl,
        json!({
            "root": root,
            "reports": [
                { "type": "dependents", "files": ["src/b.ts", "src/deleted_earlier.ts"] },
                { "type": "importUsages", "files": ["src/a.ts", "src/deleted_earlier.ts"] }
            ]
        }),
    )
    .unwrap();
    assert!(batch["reports"][0]["result"]["diagnostics"]
        .as_array()
        .is_some_and(|items| {
            items.iter().any(|item| {
                item["kind"] == "deleted-entrypoint"
                    && item["file"] == "src/deleted_earlier.ts"
                    && item["detail"] == expected
            })
        }));
    assert_eq!(
        batch["reports"][1]["result"]["warnings"],
        usages["warnings"]
    );
}

#[test]
fn shallow_clone_warns_neutrally_in_single_and_batch_calls() {
    let fixture = materialize_missing_paths_fixture();
    let src = fixture.path();
    std::fs::remove_file(src.join("src/deleted_earlier.ts")).unwrap();
    no_mistakes::test_support::git_commit_all(src, "delete earlier");
    let shallow_dir = tempfile::tempdir().unwrap();
    let root = shallow_dir.path().join("repo");
    let status = std::process::Command::new("git")
        .args(["clone", "-q", "--depth=1", "--no-local"])
        .arg(src)
        .arg(&root)
        .env_remove("GIT_DIR")
        .env_remove("GIT_COMMON_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .status()
        .unwrap();
    assert!(status.success());
    let expected = "not on disk and not known to Git: deleted earlier or misspelled";
    let deps = call(
        crate::dependents_json_impl,
        json!({ "root": root, "files": ["src/b.ts", "src/deleted_earlier.ts"] }),
    )
    .unwrap();
    assert!(deps["diagnostics"].as_array().is_some_and(|items| {
        items.iter().any(|item| {
            item["kind"] == "deleted-entrypoint"
                && item["file"] == "src/deleted_earlier.ts"
                && item["detail"] == expected
        })
    }));
    let usages = call(
        crate::import_usages_json_impl,
        json!({ "root": root, "files": ["src/a.ts", "src/deleted_earlier.ts"] }),
    )
    .unwrap();
    assert_eq!(
        usages["warnings"],
        json!([{ "path": "src/deleted_earlier.ts", "message": expected }])
    );
    let batch = call(
        crate::analyze_project::analyze_project_value_impl,
        json!({
            "root": root,
            "reports": [
                { "type": "dependents", "files": ["src/b.ts", "src/deleted_earlier.ts"] },
                { "type": "importUsages", "files": ["src/a.ts", "src/deleted_earlier.ts"] }
            ]
        }),
    )
    .unwrap();
    assert!(batch["reports"][0]["result"]["diagnostics"]
        .as_array()
        .is_some_and(|items| {
            items.iter().any(|item| {
                item["kind"] == "deleted-entrypoint"
                    && item["file"] == "src/deleted_earlier.ts"
                    && item["detail"] == expected
            })
        }));
    assert_eq!(
        batch["reports"][1]["result"]["warnings"],
        usages["warnings"]
    );
}

#[test]
fn missing_traversal_root_warns_only_when_absent() {
    for state in ["deleted", "renamed", "sparse", "present"] {
        let fixture = no_mistakes::test_support::traversal_root_fixture(state);
        for api in [
            crate::dependents_json_impl as Api,
            crate::dependencies_json_impl,
            crate::related_json_impl,
        ] {
            let body = call(
                api,
                json!({"root": fixture.path(), "files": ["src/value.mjs"]}),
            )
            .unwrap();
            if state == "present" {
                assert_eq!(body["diagnostics"], json!([]));
                continue;
            }
            assert_eq!(body["files"], json!([]));
            let diagnostics = body["diagnostics"].as_array().unwrap();
            assert!(
                diagnostics.iter().any(|item| {
                    item["kind"] == "missing-traversal-root" && item["file"] == "src/value.mjs"
                }),
                "{state}: {body}"
            );
        }
    }
}

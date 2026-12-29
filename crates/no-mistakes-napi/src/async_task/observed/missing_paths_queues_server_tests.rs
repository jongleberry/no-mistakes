//! Missing-path behavior for `queues` and `server` Node API functions
//! (standalone and batched through `analyzeProject()`).

use super::execute_json;
use napi::bindgen_prelude::Buffer;
use no_mistakes::test_support::{git_commit_all, git_init, materialize_saved_fixture};
use serde_json::{json, Value};
use std::path::PathBuf;
use tempfile::TempDir;

type Api = fn(Value) -> napi::Result<String>;

fn call(api: Api, options: Value) -> Result<Value, String> {
    let options = Buffer::from(options.to_string().into_bytes());
    match execute_json(&options, api, false) {
        Ok(output) => Ok(serde_json::from_slice(output.as_ref()).unwrap()),
        Err(error) => Err(error.reason.to_string()),
    }
}

fn fixture_repo() -> TempDir {
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/queues-server-missing-paths/fixture");
    let fixture = materialize_saved_fixture(&src);
    let root = fixture.path();
    git_init(root);
    git_commit_all(root, "base");
    std::fs::remove_file(root.join("src/staged.ts")).unwrap();
    fixture
}

const STANDALONE_APIS: [(&str, Api); 6] = [
    ("queueEdges", crate::queue_edges_json_impl),
    ("queueRelated", crate::queue_related_json_impl),
    ("serverRouteList", crate::server_route_list_json_impl),
    ("serverRouteEdges", crate::server_route_edges_json_impl),
    ("serverRouteRelated", crate::server_route_related_json_impl),
    ("serverContracts", crate::server_contracts_json_impl),
];

#[test]
fn queue_topic_selectors_survive_unmatched_and_filtered_sites() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/queues-server-missing-paths/topics");
    for (name, api) in [
        ("queueEdges", crate::queue_edges_json_impl as Api),
        ("queueRelated", crate::queue_related_json_impl),
    ] {
        for (topic, filters, empty) in [
            ("default#orders", json!([]), true),
            ("billing#billing:invoices", json!([]), false),
            ("billing#billing:invoices", json!(["orders/**"]), true),
        ] {
            let direct = call(api, json!({"root":root,"files":[topic],"filters":filters})).unwrap();
            assert_eq!(
                direct.as_array().unwrap().is_empty(),
                empty,
                "{name}: {topic}"
            );
            let batch = call(
                crate::analyze_project::analyze_project_value_impl,
                json!({"root":root,"reports":[{"type":name,"roots":[topic],"filters":filters}]}),
            )
            .unwrap();
            assert_eq!(batch["reports"][0]["result"], direct, "{name}: {topic}");
        }
    }
}

#[test]
fn standalone_queue_and_server_apis_reject_mistyped_paths() {
    let fixture = fixture_repo();
    let root = fixture.path();
    let abs_missing = root.join("src/does-not-exist.ts");
    let abs_missing = abs_missing.to_str().unwrap();

    for (name, api) in STANDALONE_APIS {
        for field in ["files", "roots"] {
            for missing in [
                "src/does-not-exist.ts",
                "./src/does-not-exist.ts",
                abs_missing,
            ] {
                let err = call(api, json!({ "root": root, field: [missing] })).unwrap_err();
                assert_eq!(err, format!("not a file: {missing}"), "{name} {field}");
            }
            let unmatched =
                call(api, json!({ "root": root, field: ["src/unrelated.ts"] })).unwrap();
            let deleted = call(api, json!({ "root": root, field: ["src/staged.ts"] })).unwrap();
            if name == "serverContracts" {
                let empty =
                    json!({ "routes": [], "diagnostics": [], "clientRefs": [], "mismatches": [] });
                assert_eq!(unmatched, empty, "{name} {field}");
                assert_eq!(deleted, empty, "{name} {field}");
            } else {
                assert_eq!(unmatched, json!([]), "{name} {field}");
                assert_eq!(deleted, json!([]), "{name} {field}");
            }
        }
    }

    for (name, api) in [
        ("queueEdges", crate::queue_edges_json_impl as Api),
        ("queueRelated", crate::queue_related_json_impl),
    ] {
        assert_eq!(
            call(
                api,
                json!({ "root": root, "files": ["src/does-not-exist.ts#sendDigest"] })
            )
            .unwrap_err(),
            "not a file: src/does-not-exist.ts",
            "{name}"
        );
        let matched = call(
            api,
            json!({ "root": root, "files": ["src/queues.ts#sendDigest"] }),
        )
        .unwrap();
        assert!(!matched.as_array().unwrap().is_empty(), "{name}");
        let other = call(
            api,
            json!({ "root": root, "files": ["src/queues.ts#other"] }),
        )
        .unwrap();
        assert_eq!(other, json!([]), "{name}");
    }

    for (name, api) in [
        ("serverRouteList", crate::server_route_list_json_impl as Api),
        ("serverRouteEdges", crate::server_route_edges_json_impl),
        ("serverRouteRelated", crate::server_route_related_json_impl),
    ] {
        let matched = call(api, json!({ "root": root, "files": ["/api/orders"] })).unwrap();
        if name == "serverRouteEdges" {
            assert_eq!(matched, json!([]), "{name}");
        } else {
            assert!(!matched.as_array().unwrap().is_empty(), "{name}");
        }
        let missing_route = call(
            api,
            json!({ "root": root, "files": ["/api/does-not-exist"] }),
        )
        .unwrap();
        assert_eq!(missing_route, json!([]), "{name}");
    }

    // `filters` globs on `serverContracts` remain unchecked.
    let glob_only = call(
        crate::server_contracts_json_impl,
        json!({ "root": root, "filters": ["src/does-not-exist/**"] }),
    )
    .unwrap();
    assert_eq!(
        glob_only,
        json!({ "routes": [], "diagnostics": [], "clientRefs": [], "mismatches": [] })
    );
}

#[test]
fn analyze_project_rejects_mistyped_queue_and_server_paths() {
    let fixture = fixture_repo();
    let root = fixture.path();
    let batch = |report: Value| {
        call(
            crate::analyze_project::analyze_project_value_impl,
            json!({ "root": root, "reports": [report] }),
        )
    };

    for report in [
        "queueEdges",
        "queueRelated",
        "serverRouteList",
        "serverRouteEdges",
        "serverRouteRelated",
        "serverContracts",
    ] {
        let err = batch(json!({ "type": report, "files": ["src/does-not-exist.ts"] })).unwrap_err();
        assert!(
            err.contains("not a file: src/does-not-exist.ts"),
            "{report}: {err}"
        );

        let ok = batch(json!({ "type": report, "files": ["src/unrelated.ts"] })).unwrap();
        let result = &ok["reports"][0]["result"];
        if report == "serverContracts" {
            assert_eq!(
                result,
                &json!({ "routes": [], "diagnostics": [], "clientRefs": [], "mismatches": [] }),
                "{report}"
            );
        } else {
            assert_eq!(result, &json!([]), "{report}");
        }
    }

    for report in ["serverRouteList", "serverRouteEdges", "serverRouteRelated"] {
        let ok = batch(json!({ "type": report, "files": ["/api/does-not-exist"] })).unwrap();
        assert_eq!(ok["reports"][0]["result"], json!([]), "{report}");
    }
}

use crate::options::{resolve_project_root, test_json_arg};
use serde_json::{json, Value};
use std::path::PathBuf;

/// Relative to this crate, which is the working directory of its tests.
const RELATIVE: &str = "../../test-cases/node-api/path-spellings/fixture";

fn absolute() -> PathBuf {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(RELATIVE);
    no_mistakes::codebase::ts_resolver::normalize_path(&root)
}

fn call(function: fn(Value) -> napi::Result<String>, options: Value) -> Value {
    serde_json::from_str(&function(test_json_arg(options)).unwrap()).unwrap()
}

#[test]
fn every_spelling_of_the_root_is_one_absolute_path() {
    let absolute = absolute();
    let slash = format!("{}/", absolute.display());
    for spelling in [RELATIVE, &format!("./{RELATIVE}/."), &slash] {
        let root = resolve_project_root(Some(spelling)).unwrap();
        assert_eq!(root.as_os_str(), absolute.as_os_str(), "{spelling}");
    }
    let cwd = std::env::current_dir().unwrap();
    for spelling in [None, Some("."), Some("./")] {
        assert_eq!(resolve_project_root(spelling).unwrap(), cwd);
    }
}

#[test]
fn file_arguments_match_in_every_spelling_alone_and_in_a_batch() {
    let root = absolute();
    let calls: [(&str, fn(Value) -> napi::Result<String>, &str); 5] = [
        (
            "queueEdges",
            crate::queue::queue_edges_json_impl,
            "api/queue.ts",
        ),
        (
            "queueRelated",
            crate::queue::queue_related_json_impl,
            "api/queue.ts",
        ),
        (
            "serverRouteList",
            crate::project::server_route_list_json_impl,
            "api/server.ts",
        ),
        (
            "serverRouteEdges",
            crate::project::server_route_edges_json_impl,
            "api/server.ts",
        ),
        (
            "serverRouteRelated",
            crate::project::server_route_related_json_impl,
            "api/server.ts",
        ),
    ];
    for (name, function, file) in calls {
        let expected = call(function, json!({"root": RELATIVE, "files": [file]}));
        assert!(!expected.as_array().unwrap().is_empty(), "{name}");
        for spelling in [format!("./{file}"), root.join(file).display().to_string()] {
            let alone = call(function, json!({"root": root, "files": [spelling]}));
            assert_eq!(alone, expected, "{name} {spelling}");
            let batch = call(
                crate::analyze_project::analyze_project_json_impl,
                json!({"root": root, "reports": [{"type": name, "files": [spelling]}]}),
            );
            assert_eq!(batch["reports"][0]["result"], expected, "{name} {spelling}");
        }
    }
}

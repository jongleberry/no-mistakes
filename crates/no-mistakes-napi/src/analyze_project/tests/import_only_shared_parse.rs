use super::*;
use serde_json::{json, Value};
use std::path::PathBuf;

#[test]
fn forbidden_dependency_globs_and_dependency_reports_share_one_graph() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/forbidden-dependencies-globs/fixture"),
    );
    let standalone: Value = serde_json::from_str(
        &crate::check_json_impl(crate::options::test_json_arg(json!({"root": root}))).unwrap(),
    )
    .unwrap();
    let options = super::options_test_support::parse_options::<AnalyzeProjectOptions>(
        &json!({
            "root": root,
            "reports": [
                { "type": "check", "includeSuppressed": true },
                { "type": "dependencies", "files": ["backend/services/service.mts"],
                  "relationships": ["import"] }
            ]
        })
        .to_string(),
    )
    .unwrap();
    let context = context::AnalyzeProjectContext::prepare(&options).unwrap();
    let results = options
        .reports
        .iter()
        .map(|request| {
            super::options_test_support::report_value(
                &run_report(request, &options, &context).unwrap(),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(results[0]["rules"], standalone["rules"]);
    assert_eq!(results[0]["rules"].as_array().unwrap().len(), 8);
    assert!(results[0]["suppressed"]
        .as_array()
        .unwrap()
        .iter()
        .any(|item| item["file"] == "web/suppressed.mts"));
    assert!(results[1]["files"]
        .as_array()
        .unwrap()
        .iter()
        .any(|item| item["path"] == "shared/testing/helper.mts"));
    assert_eq!(context.graph_build_count(), 1);
}

fn lazy_import_root() -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/lazy-import/fixture"),
    )
}

fn report_paths(value: &Value, index: usize) -> Vec<String> {
    value["reports"][index]["result"]["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|entry| entry["path"].as_str().map(str::to_string))
        .collect()
}

#[test]
fn overlapping_import_only_dependency_reports_parse_each_file_once() {
    let root = lazy_import_root();
    let observer = no_mistakes::diagnostics::InvocationObserver::new(true);
    let output = {
        let _guard = no_mistakes::diagnostics::InvocationGuard::install(observer.clone());
        analyze_project_json_impl(crate::options::test_json_arg(
            json!({
                "root": root,
                "reports": [
                    {
                        "id": "a",
                        "type": "dependencies",
                        "files": ["src/a.mts"],
                        "relationships": ["import-static"]
                    },
                    {
                        "id": "a-again",
                        "type": "dependencies",
                        "files": ["src/a.mts"],
                        "relationships": ["import-static"]
                    },
                    {
                        "id": "unrelated",
                        "type": "dependencies",
                        "files": ["src/unrelated.mts"],
                        "relationships": ["import-static"]
                    }
                ]
            })
            .to_string(),
        ))
        .unwrap()
    };
    let value: Value = serde_json::from_str(&output).unwrap();
    let first = report_paths(&value, 0);
    let second = report_paths(&value, 1);
    let unrelated = report_paths(&value, 2);
    assert!(
        first.iter().any(|path| path.ends_with("src/b.mts")),
        "{first:?}"
    );
    assert_eq!(first, second);
    assert!(
        unrelated
            .iter()
            .any(|path| path.ends_with("src/unrelated-dep.mts")),
        "{unrelated:?}"
    );
    assert!(
        !first.iter().any(|path| path.contains("unrelated")),
        "{first:?}"
    );

    let work = observer.snapshot().work;
    assert_eq!(work["parse.files"], 4, "{work:#?}");
    assert_eq!(work["source.reads"], 4, "{work:#?}");
    assert_eq!(work["graph.builds"], 1, "{work:#?}");
}

#[test]
fn overlapping_import_only_reports_share_one_graph_and_shared_neighbors() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/lazy-import-shared/fixture"),
    );
    let observer = no_mistakes::diagnostics::InvocationObserver::new(true);
    let output = {
        let _guard = no_mistakes::diagnostics::InvocationGuard::install(observer.clone());
        analyze_project_json_impl(crate::options::test_json_arg(
            json!({
                "root": root,
                "reports": [
                    {
                        "id": "a",
                        "type": "dependencies",
                        "files": ["src/a.mts"],
                        "relationships": ["import-static"]
                    },
                    {
                        "id": "c",
                        "type": "dependencies",
                        "files": ["src/c.mts"],
                        "relationships": ["import-static"]
                    }
                ]
            })
            .to_string(),
        ))
        .unwrap()
    };
    let value: Value = serde_json::from_str(&output).unwrap();
    let from_a = report_paths(&value, 0);
    let from_c = report_paths(&value, 1);
    assert!(
        from_a.iter().any(|path| path.ends_with("src/b.mts")),
        "{from_a:?}"
    );
    assert!(
        from_c.iter().any(|path| path.ends_with("src/b.mts")),
        "{from_c:?}"
    );
    assert!(
        !from_a.iter().any(|path| path.ends_with("src/c.mts")),
        "{from_a:?}"
    );
    assert!(
        !from_c.iter().any(|path| path.ends_with("src/a.mts")),
        "{from_c:?}"
    );

    let work = observer.snapshot().work;
    assert_eq!(work["parse.files"], 3, "{work:#?}");
    assert_eq!(work["graph.builds"], 1, "{work:#?}");
}

#[test]
fn mixed_dependents_still_seed_later_import_only_reports() {
    let root = lazy_import_root();
    let observer = no_mistakes::diagnostics::InvocationObserver::new(true);
    let output = {
        let _guard = no_mistakes::diagnostics::InvocationGuard::install(observer.clone());
        analyze_project_json_impl(crate::options::test_json_arg(
            json!({
                "root": root,
                "reports": [
                    {
                        "id": "dependents",
                        "type": "dependents",
                        "files": ["src/b.mts"],
                        "relationships": ["import-static"]
                    },
                    {
                        "id": "a",
                        "type": "dependencies",
                        "files": ["src/a.mts"],
                        "relationships": ["import-static"]
                    },
                    {
                        "id": "unrelated",
                        "type": "dependencies",
                        "files": ["src/unrelated.mts"],
                        "relationships": ["import-static"]
                    }
                ]
            })
            .to_string(),
        ))
        .unwrap()
    };
    let value: Value = serde_json::from_str(&output).unwrap();
    let from_a = report_paths(&value, 1);
    let unrelated = report_paths(&value, 2);
    assert!(
        from_a.iter().any(|path| path.ends_with("src/b.mts")),
        "{from_a:?}"
    );
    assert!(
        unrelated
            .iter()
            .any(|path| path.ends_with("src/unrelated-dep.mts")),
        "{unrelated:?}"
    );
    assert!(
        !from_a.iter().any(|path| path.contains("unrelated")),
        "{from_a:?}"
    );
    let work = observer.snapshot().work;
    assert!(work["graph.builds"] >= 1, "{work:#?}");
}

#[test]
fn ineligible_reports_do_not_block_import_only_graph_seed() {
    // Mixed includeSymbols/workspace reports used to build the canonical graph
    // inside par_iter and deadlock (release Validate job 104231016976).
    // The missing file is deleted in a repository of its own: outside Git the
    // same request rejects, and release validation runs from a source archive.
    let fixture = no_mistakes::test_support::materialize_saved_fixture(&lazy_import_root());
    let root = fixture.path();
    let missing = root.join("src/missing.mts");
    std::fs::copy(root.join("src/b.mts"), &missing).unwrap();
    no_mistakes::test_support::git_init(root);
    no_mistakes::test_support::git_commit_all(root, "add the file");
    std::fs::remove_file(missing).unwrap();
    no_mistakes::test_support::git_commit_all(root, "delete the file");
    let observer = no_mistakes::diagnostics::InvocationObserver::new(true);
    let output = {
        let _guard = no_mistakes::diagnostics::InvocationGuard::install(observer.clone());
        analyze_project_json_impl(crate::options::test_json_arg(
            json!({
                "root": root,
                "reports": [
                    {
                        "id": "missing",
                        "type": "dependencies",
                        "files": ["src/missing.mts"],
                        "relationships": ["import-static"]
                    },
                    {
                        "id": "symbols",
                        "type": "dependencies",
                        "files": ["src/a.mts"],
                        "relationships": ["import-static"],
                        "includeSymbols": true
                    },
                    {
                        "id": "workspace",
                        "type": "dependencies",
                        "files": ["src/a.mts"],
                        "relationships": ["workspace"]
                    },
                    {
                        "id": "a",
                        "type": "dependencies",
                        "files": ["src/a.mts"],
                        "relationships": ["import-static"]
                    },
                    {
                        "id": "unrelated",
                        "type": "dependencies",
                        "files": ["src/unrelated.mts"],
                        "relationships": ["import-static"]
                    }
                ]
            })
            .to_string(),
        ))
        .unwrap()
    };
    let value: Value = serde_json::from_str(&output).unwrap();
    let from_a = report_paths(&value, 3);
    let unrelated = report_paths(&value, 4);
    assert!(
        from_a.iter().any(|path| path.ends_with("src/b.mts")),
        "{from_a:?}"
    );
    assert!(
        unrelated
            .iter()
            .any(|path| path.ends_with("src/unrelated-dep.mts")),
        "{unrelated:?}"
    );
    let work = observer.snapshot().work;
    assert!(work["graph.builds"] >= 1, "{work:#?}");
}

#[test]
fn import_only_union_merges_distinct_relationships() {
    let root = lazy_import_root();
    let value: Value = serde_json::from_str(
        &analyze_project_json_impl(crate::options::test_json_arg(
            json!({
                "root": root,
                "reports": [
                    {
                        "id": "static",
                        "type": "dependencies",
                        "files": ["src/a.mts"],
                        "relationships": ["import-static"]
                    },
                    {
                        "id": "dynamic",
                        "type": "dependencies",
                        "files": ["src/unrelated.mts"],
                        "relationships": ["import-dynamic"]
                    }
                ]
            })
            .to_string(),
        ))
        .unwrap(),
    )
    .unwrap();
    let from_a = report_paths(&value, 0);
    assert!(
        from_a.iter().any(|path| path.ends_with("src/b.mts")),
        "{from_a:?}"
    );
    assert_eq!(value["reports"].as_array().unwrap().len(), 2);
}

#[test]
fn lumora_preserves_dotted_edges_in_both_scope_orders() {
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/tsconfig/lumora/scopes");
    let run = |reports: Value| {
        let output = analyze_project_json_impl(crate::options::test_json_arg(
            json!({"root": root, "reports": reports}).to_string(),
        ))
        .unwrap();
        let value: Value = serde_json::from_str(&output).unwrap();
        value["reports"]
            .as_array()
            .unwrap()
            .iter()
            .map(|report| report["result"].clone())
            .collect::<Vec<_>>()
    };
    let legacy = json!({"type": "check"});
    let covering = json!({"type": "dependents", "files": ["cove/shimmer.css.js"], "relationships": ["import"]});
    let check = run(json!([legacy])).remove(0);
    let dependents = run(json!([covering])).remove(0);
    let forward = run(json!([legacy, covering]));
    let reverse = run(json!([covering, legacy]));
    assert_eq!(check["rules"], json!([]));
    assert_eq!(dependents["files"][0]["path"], "cove/prism.ts");
    assert_eq!(forward, [check.clone(), dependents.clone()]);
    assert_eq!(reverse, [dependents, check]);
}

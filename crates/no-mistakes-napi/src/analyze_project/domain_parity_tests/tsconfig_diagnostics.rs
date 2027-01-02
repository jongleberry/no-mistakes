//! A batch builds one graph and its reports share it. A report must still name
//! the same tsconfig problems as its separate call, which builds its own graph.

use super::*;

type SeparateCall = fn(Value) -> napi::Result<String>;

const GRAPH_REPORTS: [(&str, SeparateCall); 3] = [
    ("dependencies", crate::codebase::dependencies_json_impl),
    ("dependents", crate::codebase::dependents_json_impl),
    ("related", crate::codebase::related_json_impl),
];

fn nested_discovery(name: &str) -> PathBuf {
    repo_fixture(&["fixtures", "tsconfig", "nested-discovery", name])
}

fn separate(root: &Path, report: &Value) -> Value {
    let (_, call) = GRAPH_REPORTS
        .iter()
        .find(|(name, _)| report["type"] == *name)
        .unwrap();
    let mut options = report.clone();
    let map = options.as_object_mut().unwrap();
    map.remove("type");
    map.insert("root".into(), json!(root));
    parse_json(call(options).unwrap())["diagnostics"].clone()
}

fn batch(root: &Path, reports: &[Value]) -> Vec<Value> {
    report_results(&analyze_project_json_impl(json!({"root": root, "reports": reports})).unwrap())
        .into_iter()
        .map(|report| report["diagnostics"].clone())
        .collect()
}

fn graph_reports(root: &Path) -> Vec<Value> {
    let files = no_mistakes::codebase::ts_source::discover_files(root, &[])
        .into_iter()
        .filter(|path| no_mistakes::codebase::dependencies::extract::is_indexable(path))
        .map(|path| no_mistakes::codebase::ts_source::relative_slash_path(root, &path))
        .collect::<Vec<_>>();
    let mut reports = Vec::new();
    for file in &files {
        for (name, _) in GRAPH_REPORTS {
            for relationships in [json!([]), json!(["import"])] {
                reports
                    .push(json!({"type": name, "files": [file], "relationships": relationships}));
            }
        }
        // Import-only dependency reports have their own graphs: one that grows
        // with the walk, and one per set of candidate bounds.
        for (option, value) in [("depth", json!(1)), ("candidateInclude", json!(["**"]))] {
            reports.push(json!({
                "type": "dependencies", "files": [file], "relationships": ["import"], option: value,
            }));
        }
    }
    reports
}

fn kinds(diagnostics: &Value) -> Vec<&str> {
    diagnostics
        .as_array()
        .unwrap()
        .iter()
        .map(|diagnostic| diagnostic["kind"].as_str().unwrap())
        .collect()
}

fn names_ambiguous_file(diagnostics: &Value, file: &str) -> bool {
    diagnostics
        .as_array()
        .unwrap()
        .iter()
        .any(|diagnostic| diagnostic["kind"] == "ambiguous-ownership" && diagnostic["file"] == file)
}

fn import_dependencies_report(depth: Option<usize>) -> Value {
    let mut report = json!({
        "type": "dependencies",
        "files": ["src/entry.ts"],
        "relationships": ["import"],
    });
    if let Some(depth) = depth {
        report["depth"] = json!(depth);
    }
    report
}

fn separate_and_batched(root: &Path, report: &Value) -> [Value; 2] {
    let companion = json!({
        "type": "dependencies",
        "files": ["src/price.ts"],
        "relationships": ["import"],
    });
    let batched = batch(root, &[report.clone(), companion]).remove(0);
    [separate(root, report), batched]
}

#[test]
fn the_depth_limit_names_the_uncovered_file_it_reached() {
    let root = nested_discovery("solution-undecided-reached");
    let report = import_dependencies_report(Some(1));
    for diagnostics in separate_and_batched(&root, &report) {
        assert!(
            names_ambiguous_file(&diagnostics, "scripts/report.ts"),
            "{diagnostics}"
        );
    }
}

#[test]
fn traversal_names_an_uncovered_file_with_no_imports() {
    let root = nested_discovery("solution-undecided-reached");
    let report = import_dependencies_report(None);
    for diagnostics in separate_and_batched(&root, &report) {
        assert!(
            names_ambiguous_file(&diagnostics, "scripts/leaf.ts"),
            "{diagnostics}"
        );
    }
}

fn compare_graph_reports(projects: &[&str]) -> std::collections::BTreeSet<String> {
    let mut problems = std::collections::BTreeSet::new();
    let mut mismatches = Vec::new();
    for &name in projects {
        let root = nested_discovery(name);
        let mut reports = graph_reports(&root);
        let mut expected = reports
            .iter()
            .map(|report| separate(&root, report))
            .collect::<Vec<_>>();
        for diagnostics in &expected {
            problems.extend(kinds(diagnostics).into_iter().map(str::to_owned));
        }
        for (report, expected) in reports.iter().zip(&expected) {
            let alone = batch(&root, std::slice::from_ref(report));
            if &alone[0] != expected {
                mismatches.push(format!("{name}: {report} alone"));
            }
        }
        for order in ["dependencies first", "dependencies last"] {
            for ((report, expected), actual) in
                reports.iter().zip(&expected).zip(batch(&root, &reports))
            {
                if &actual != expected {
                    mismatches.push(format!(
                        "{name}: {report} with {order}: {:?} instead of {:?}",
                        kinds(&actual),
                        kinds(expected)
                    ));
                }
            }
            reports.reverse();
            expected.reverse();
        }
    }
    assert!(mismatches.is_empty(), "{mismatches:#?}");
    problems
}

#[path = "graph_parity_groups.rs"]
mod graph_parity_tests;

#[test]
fn a_dependents_report_names_a_test_in_an_undecided_folder_after_another_report() {
    let root = nested_discovery("solution-undecided-blocked");
    let dependents = json!({"type": "dependents", "files": ["src/root.ts"]});
    let related = json!({"type": "related", "files": ["src/root.ts"]});
    let dependencies = json!({"type": "dependencies", "files": ["src/root.ts"]});
    let expected = separate(&root, &dependents);
    let named = expected.as_array().unwrap().iter();
    assert_eq!(
        named
            .map(|problem| problem["file"].as_str())
            .collect::<Vec<_>>(),
        [None, Some("mid/web/src/a.test.ts")]
    );
    let alone = batch(&root, std::slice::from_ref(&dependents));
    assert_eq!(alone, std::slice::from_ref(&expected));
    let together = batch(&root, &[dependencies, dependents, related]);
    assert_eq!(kinds(&together[0]), ["invalid-config"]);
    assert_eq!(together[1..], [expected.clone(), expected]);
}

#[test]
fn workspace_entry_dependents_skip_unrelated_config_gaps_in_standalone_and_batch() {
    let root = repo_fixture(&[
        "crates",
        "no-mistakes",
        "fixtures",
        "ts-resolver",
        "config-links-workspace-entry",
    ]);
    let reports = [
        json!({"type": "dependents", "files": ["packages/ui/src/index.ts"]}),
        json!({"type": "related", "files": ["packages/ui/src/index.ts"]}),
        json!({"type": "dependencies", "files": ["packages/app/package.json"]}),
        json!({"type": "dependents", "files": ["base/tsconfig.json"]}),
        json!({"type": "dependencies", "files": ["missing-base/tsconfig.build.json"]}),
    ];
    let standalone: Vec<Value> = reports.iter().map(|r| separate(&root, r)).collect();
    let batched = batch(&root, &reports);
    assert_eq!(batched, standalone);

    for index in 0..3 {
        assert_eq!(standalone[index], json!([]), "report {}", reports[index]);
    }
    for index in 3..5 {
        let diags = standalone[index].as_array().unwrap();
        assert!(
            diags.iter().any(|d| d["kind"] == "invalid-extends"
                && d["config"] == "missing-base/tsconfig.build.json"),
            "report {}: {diags:?}",
            reports[index]
        );
    }
}

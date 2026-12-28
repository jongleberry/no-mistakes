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

// Keep the two diagnostic witnesses together since nextest runs each test in
// its own process. Other groups only need to compare their reports.
const DIAGNOSTIC_PROJECTS: &[&str] = &["scan-overlap", "invalid-nested"];

#[test]
fn graph_parity_diagnostic_kinds() {
    let problems = compare_graph_reports(DIAGNOSTIC_PROJECTS);
    assert!(problems.contains("ambiguous-ownership"), "{problems:?}");
    assert!(problems.contains("invalid-config"), "{problems:?}");
}

// Generate the inventory check from the same groups as the tests so a new
// fixture cannot silently miss parity coverage.
macro_rules! graph_parity_groups {
    ($($test:ident => [$($project:literal),+ $(,)?]),+ $(,)?) => {
        $(
            #[test]
            fn $test() {
                compare_graph_reports(&[$($project),+]);
            }
        )+

        #[test]
        fn graph_parity_covers_every_project() {
            let mut covered = DIAGNOSTIC_PROJECTS.to_vec();
            $(covered.extend([$($project),+]);)+
            covered.sort_unstable();
            let mut discovered = std::fs::read_dir(nested_discovery("")).unwrap()
                .map(|entry| entry.unwrap())
                .filter(|entry| entry.file_type().unwrap().is_dir())
                .map(|entry| entry.file_name().into_string().unwrap())
                .collect::<Vec<_>>();
            discovered.sort_unstable();
            assert_eq!(covered, discovered);
        }
    };
}

graph_parity_groups! {
    graph_parity_ownership => [
        "ambient-ownership",
        "ambiguous-references",
        "covering-beats-nearest-uncovered",
        "restrictive-ownership",
    ],
    graph_parity_fallback => [
        "coverage-fallback",
        "no-covering-config",
    ],
    graph_parity_extends => [
        "cross-directory-include",
        "extends-package",
        "extends-root",
        "invalid-nested-extends",
        "invalid-workspace",
    ],
    graph_parity_javascript => [
        "js-allow",
        "js-default",
        "jsconfig",
        "nested-without-paths",
    ],
    graph_parity_config_use => [
        "scan-config-use",
    ],
    graph_parity_references => [
        "scan-broken-reference",
        "scan-invalid-reference",
        "scan-reference-order",
        "scan-reference-root-sibling",
    ],
    graph_parity_scan => [
        "scan-config-use-injected",
        "scan-package-extends",
        "scan-rooted-overlap",
    ],
    graph_parity_aliases => [
        "shadowed-alias",
        "sibling-alias",
        "solution-aliases-different-siblings",
        "solution-aliases-different-siblings-clean",
    ],
    graph_parity_primary => [
        "solution-aliases-in-primary",
        "solution-aliases-in-primary-clean",
        "solution-base-url-in-primary",
    ],
    graph_parity_siblings => [
        "solution-aliases-shared-siblings",
        "solution-aliases-shared-siblings-clean",
        "solution-base-url-shared-siblings",
    ],
    graph_parity_solutions => [
        "solution-no-aliases-in-directory",
        "solution-no-aliases-in-directory-clean",
        "solution-references",
        "solution-root-legacy",
    ],
    graph_parity_undecided => [
        "solution-undecided-blocked",
        "solution-undecided-nested",
        "solution-undecided-reached",
    ],
    graph_parity_workspace => [
        "issue",
        "solution-undecided-root",
        "solution-undecided-workspace",
        "workspace-package",
        "two-levels",
    ],
    graph_parity_uncovered => [
        "uncovered-exclude-tests",
        "uncovered-include-src",
        "uncovered-js-no-allow",
        "uncovered-nested-excludes-tests",
    ],
}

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

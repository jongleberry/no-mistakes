use super::*;
use std::path::PathBuf;

fn facts(file: &str) -> TypeScriptModuleFacts {
    let result = analyze_typescript_modules(&TypeScriptModulesOptions {
        root: Some(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../fixtures/typescript-module-facts"),
        ),
        files: vec![PathBuf::from(file)],
    })
    .unwrap();
    let facts = result.modules.into_iter().next().unwrap().facts;
    assert!(
        facts.diagnostics.is_empty(),
        "fixture must parse cleanly: {:?}",
        facts.diagnostics
    );
    facts
}

fn selectors(file: &str) -> Vec<Vec<String>> {
    let mut proven = facts(file).dynamic_import_selectors;
    proven.sort_by_key(|(start, _, _)| *start);
    proven.into_iter().map(|(_, names, _)| names).collect()
}

#[test]
fn loader_default_in_jsx_is_proven_and_mixed_use_is_not() {
    // Jsx, the attribute and child loaders, `.then` (Name), then the bare loader.
    assert_eq!(
        selectors("dynamic-selectors-jsx.tsx"),
        [["default"], ["default"], ["default"], ["Name"], ["default"]]
    );
}

#[test]
fn returned_import_selectors_follow_one_local_return() {
    assert_eq!(
        selectors("dynamic-selectors-returned.ts"),
        [vec!["default"], vec!["A", "B"], vec!["C", "D"]]
    );
}

#[test]
fn recovered_static_return_does_not_prove_a_selector() {
    let result = analyze_typescript_modules(&TypeScriptModulesOptions {
        root: Some(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../fixtures/typescript-module-facts"),
        ),
        files: vec![PathBuf::from("dynamic-selectors-returned-static.ts")],
    })
    .unwrap();
    let facts = &result.modules[0].facts;
    assert!(
        !facts.diagnostics.is_empty(),
        "a return in a class static block is a diagnosed recovery"
    );
    assert!(facts.dynamic_import_selectors.is_empty());
}

#[test]
fn dynamic_import_selectors_record_only_proven_forms() {
    let names = selectors("dynamic-selectors.ts");
    let expected: Vec<Vec<&str>> = vec![
        vec!["A"],
        vec!["A"],
        vec!["B"],
        vec!["C", "D"],
        vec!["default"],
        vec!["default"],
        vec!["default"],
        vec!["default"],
        vec!["default"],
        vec!["default"],
        vec!["default"],
        vec!["default"],
        vec!["E", "F"],
        vec!["G"],
        vec!["A"],
        vec!["a"],
        vec!["A"],
    ];
    assert_eq!(names, expected);
}

#[test]
fn discarded_import_results_are_isolated_from_export_policy_selectors() {
    let facts = facts("dynamic-selectors-unused.mts");
    let discarded: Vec<_> = facts
        .loads
        .iter()
        .filter(|load| facts.discarded_loads.contains(&load.span.start))
        .map(|load| load.specifier.as_str())
        .collect();
    assert_eq!(
        discarded,
        [
            "./bare",
            "./awaited",
            "./void",
            "./unused",
            "./typed",
            "./promise"
        ]
    );
    assert!(facts.dynamic_import_selectors.is_empty());
    let public = serde_json::to_value(&facts).unwrap();
    let mut without_discarded = facts.clone();
    without_discarded.discarded_loads.clear();
    assert_eq!(public, serde_json::to_value(without_discarded).unwrap());
}

#[test]
fn module_reads_name_the_exports_each_load_may_use() {
    let facts = facts("module-reads.tsx");
    let mut reads: Vec<_> = facts
        .module_reads()
        .into_iter()
        .filter(|read| read.specifier.starts_with("./"))
        .map(|read| (read.specifier, read.names))
        .collect();
    reads.sort();
    let default = Some(vec!["default"]);
    assert_eq!(
        reads,
        [
            ("./lazy-block", default.clone()),
            ("./lazy-expression", default.clone()),
            ("./lazy-function", default.clone()),
            ("./local-wrapper", None),
            ("./member", Some(vec!["one"])),
            ("./member-wrapper", None),
            ("./next-dynamic", default),
            ("./next-named", Some(vec!["Chart"])),
            ("./other-react-function", None),
            ("./partly-unused", Some(vec!["used", "used", "nested"])),
            ("./public", Some(vec!["shown"])),
            ("./returned", None),
            ("./side-effect", Some(vec![])),
            ("./tags", Some(vec!["Item", "List"])),
            ("./tags-passed", None),
            ("./type", Some(vec!["Widget"])),
            ("./type-module", None),
            ("./whole", None),
        ]
    );
}

#[test]
fn import_equals_may_read_every_export_beside_a_narrower_require() {
    use no_mistakes_ts_facts::extract::ImportKind;
    let result = analyze_typescript_modules(&TypeScriptModulesOptions {
        root: Some(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../fixtures/typescript-module-facts"),
        ),
        files: vec![PathBuf::from("module-reads-import-equals.cts")],
    })
    .unwrap();
    let reads = result.modules[0].facts.module_reads();
    let reads: Vec<_> = reads
        .iter()
        .map(|read| (read.specifier, read.kind, &read.names, read.namespace))
        .collect();
    assert_eq!(
        reads,
        [
            ("./prices", ImportKind::Require, &Some(vec!["tax"]), None),
            ("./prices", ImportKind::Require, &None, Some("prices")),
            ("./types", ImportKind::Type, &None, Some("types")),
        ]
    );
}

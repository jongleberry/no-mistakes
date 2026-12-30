// no-mistakes-disable-file test-correspondence: covers components/mdx.rs
use std::path::PathBuf;

#[test]
fn mdx_esm_shapes_follow_blank_lines_comments_and_jsx_and_exclude_containers() {
    use crate::codebase::queries::dead_exports::{run_json, DeadExportsArgs};
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/mdx-esm-shapes"),
    );
    let run = |file: &str| -> serde_json::Value {
        let json = run_json(DeadExportsArgs {
            file: PathBuf::from(file),
            names: vec![],
            root: Some(root.clone()),
            json: true,
            format: None,
            tsconfig: None,
        })
        .unwrap_or_else(|err| panic!("dead-exports on {file}: {err}"));
        serde_json::from_str(&json).unwrap()
    };
    let helper = run("helper.ts");
    assert_eq!(helper["partial"], false, "{helper}");
    let results = helper["results"].as_array().unwrap();
    let count_of = |name: &str| {
        results
            .iter()
            .find(|r| r["name"] == name)
            .unwrap_or_else(|| panic!("missing {name} in {helper}"))["importerCount"]
            .as_u64()
            .unwrap()
    };
    for name in [
        "blankExportHelper",
        "multilineImportHelper",
        "afterCommentHelper",
        "afterJsxHelper",
        "nestedJsxHelper",
    ] {
        assert_eq!(count_of(name), 1, "{name} should be imported: {helper}");
    }
    assert_eq!(count_of("unusedHelper"), 0, "{helper}");
    for ignored in ["fenced.ts", "quoted.ts", "listed.ts"] {
        let report = run(ignored);
        assert_eq!(report["partial"], false, "{ignored}: {report}");
        assert_eq!(
            report["results"][0]["importerCount"], 0,
            "{ignored} must be excluded: {report}"
        );
    }
}

#[test]
fn mdx_parse_error_reports_component_resource_gap() {
    use crate::codebase::queries::dead_exports::{run_json, DeadExportsArgs};
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/mdx-parse-gap"),
    );
    let json = run_json(DeadExportsArgs {
        file: PathBuf::from("helper.ts"),
        names: vec![],
        root: Some(root),
        json: true,
        format: None,
        tsconfig: None,
    })
    .expect("dead-exports on mdx-parse-gap");
    let report: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(report["partial"], true, "{report}");
    let incomplete = report["incompleteFiles"].as_array().unwrap();
    assert!(
        incomplete
            .iter()
            .any(|entry| entry["file"] == "broken.mdx"
                && entry["reason"] == "component-resource-gap"),
        "expected broken.mdx component-resource-gap in {report}"
    );
}

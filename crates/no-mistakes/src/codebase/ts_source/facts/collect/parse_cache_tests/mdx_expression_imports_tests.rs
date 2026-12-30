// no-mistakes-disable-file test-correspondence: covers components/mdx_expressions.rs
use std::path::{Path, PathBuf};

fn fixture_root(name: &str) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases")
            .join(name),
    )
}

#[test]
fn mdx_expressions_follow_literal_imports_and_preserve_offsets() {
    use super::super::components;
    use crate::codebase::queries::importers::{run_json, ImportersArgs};

    let source = concat!(
        "{await import(\"./widget.js\")}\n\n",
        "{/* import(\"./commented.js\") */}\n\n",
        "<Loader load={() => import(\"./lazy.js\")} />\n",
    );
    let proj = components::script(Path::new("page.mdx"), source).expect("mdx projection");
    assert!(proj.gap.is_none(), "unexpected gap: {:?}", proj.gap);
    assert_eq!(proj.text.len(), source.len());
    assert_eq!(
        proj.text.find("import(\"./widget.js\")"),
        source.find("import(\"./widget.js\")")
    );
    assert_eq!(
        proj.text.find("import(\"./lazy.js\")"),
        source.find("import(\"./lazy.js\")")
    );
    assert!(!proj.text.contains("commented.js"));

    let root = fixture_root("mdx-expression-imports");
    for target in [
        "widget.js",
        "lazy.js",
        "nested.js",
        "options.js",
        "quoted.js",
        "listed.js",
    ] {
        let json = run_json(ImportersArgs {
            file: PathBuf::from(target),
            tests: false,
            root: Some(root.clone()),
            tsconfig: None,
            format: None,
            json: true,
        })
        .expect("importers run_json");
        let report: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(report["partial"], false, "{target}: {report}");
        assert!(
            report["directImporters"]
                .as_array()
                .unwrap()
                .iter()
                .any(|v| v == "page.mdx"),
            "{target}: expected page.mdx in {report}"
        );
    }
}

#[test]
fn mdx_expressions_report_gap_for_non_literal_dynamic_import() {
    use super::super::components;
    use crate::codebase::queries::importers::{run_json, ImportersArgs};

    let proj = components::script(Path::new("dynamic.mdx"), "{await import(widgetName)}\n")
        .expect("mdx projection");
    assert!(proj.gap.is_some(), "expected gap for non-literal import()");

    let root = fixture_root("mdx-expression-import-gap");
    let json = run_json(ImportersArgs {
        file: PathBuf::from("widget.js"),
        tests: false,
        root: Some(root),
        tsconfig: None,
        format: None,
        json: true,
    })
    .expect("importers run_json");
    let report: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(report["partial"], true, "{report}");
    assert_eq!(report["incompleteFiles"].as_array().unwrap().len(), 1);
    assert!(
        report["incompleteFiles"]
            .as_array()
            .unwrap()
            .iter()
            .any(|entry| entry["file"] == "dynamic.mdx"
                && entry["reason"] == "component-resource-gap"),
        "expected component-resource-gap in {report}"
    );
}

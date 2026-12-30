// no-mistakes-disable-file test-correspondence: covers components/mdx.rs, components.rs, and map.rs
use std::path::{Path, PathBuf};

#[test]
fn mdx_script_extracts_only_top_level_esm_imports_and_reexports() {
    let source = concat!(
        "---\ntitle: Guide\n---\n\n",
        "import { Note } from \"./note.jsx\"\n",
        "import * as Icons from \"./icons.jsx\"\n",
        "import {\n  Card,\n  Panel,\n} from \"./layout.jsx\"\n",
        "export { Note } from \"./note.jsx\"\n",
        "export * from \"./shared.jsx\"\n\n",
        "import { Inline } from \"./inline.jsx\"\n\n<Inline />\n\n",
        "Prose mentioning import statements must not become edges.\n\n",
        "Use `import { CodeSpan } from \"./span.jsx\"` in prose.\n\n",
        "```jsx\nimport { Fenced } from \"./fenced.jsx\"\n```\n\n",
        "    import { Indented } from \"./indented.jsx\"\n\n",
        "> import { Quoted } from \"./quoted.jsx\"\n\n",
        "- import { Listed } from \"./listed.jsx\"\n",
    );
    let proj = super::super::components::script(Path::new("page.mdx"), source)
        .expect("mdx script projection");
    assert!(proj.gap.is_none(), "unexpected gap: {:?}", proj.gap);
    assert_eq!(
        proj.text.len(),
        source.len(),
        "byte offsets must be preserved"
    );
    assert!(proj.text.contains("import { Note } from \"./note.jsx\""));
    assert!(proj.text.contains("import * as Icons from \"./icons.jsx\""));
    assert!(proj
        .text
        .contains("import {\n  Card,\n  Panel,\n} from \"./layout.jsx\""));
    assert!(proj.text.contains("export { Note } from \"./note.jsx\""));
    assert!(proj.text.contains("export * from \"./shared.jsx\""));
    assert!(proj
        .text
        .contains("import { Inline } from \"./inline.jsx\""));
    assert!(!proj.text.contains("<Inline />"));
    assert!(!proj.text.contains("prose"));
    assert!(!proj.text.contains("CodeSpan"));
    assert!(!proj.text.contains("Fenced"));
    assert!(!proj.text.contains("Indented"));
    assert!(!proj.text.contains("Quoted"));
    assert!(!proj.text.contains("Listed"));
}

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

#[test]
fn mdx_imports_build_graph_and_count_dead_exports() {
    use crate::codebase::dependencies::graph::{DepGraph, EdgeKind, GraphBuildPlan, NodeId};
    use crate::codebase::queries::dead_exports::{run_json, DeadExportsArgs};
    use crate::codebase::ts_resolver::load_tsconfig;
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/mdx-imports"),
    );
    let tsconfig =
        load_tsconfig(&root.join("tsconfig.json")).expect("load tsconfig for mdx-imports");
    let graph = DepGraph::build_with_plan(&root, &tsconfig, GraphBuildPlan::all())
        .expect("build DepGraph for mdx-imports");
    let page = NodeId::file(root.join("page.mdx"));
    let note = NodeId::file(root.join("note.jsx"));
    let badge = NodeId::file(root.join("src/components/badge.astro"));
    let has_dep = |target: &NodeId| {
        graph
            .dependencies_of_node(&page)
            .into_iter()
            .flatten()
            .any(|(to, kind)| {
                to == target && matches!(*kind, EdgeKind::Import | EdgeKind::AssetImport)
            })
    };
    assert!(has_dep(&note), "page.mdx should depend on note.jsx");
    assert!(
        has_dep(&badge),
        "page.mdx should depend on src/components/badge.astro via ~/ alias"
    );
    for ignored in ["fenced.jsx", "indented.jsx", "quoted.jsx"] {
        assert!(
            !has_dep(&NodeId::file(root.join(ignored))),
            "page.mdx must not depend on {ignored}"
        );
    }

    let note_json = run_json(DeadExportsArgs {
        file: PathBuf::from("note.jsx"),
        names: vec![],
        root: Some(root.clone()),
        json: true,
        format: None,
        tsconfig: None,
    })
    .expect("dead-exports on note.jsx");
    let note_report: serde_json::Value = serde_json::from_str(&note_json).unwrap();
    assert_eq!(note_report["partial"], false);
    assert_eq!(note_report["results"][0]["name"], "Note");
    assert_eq!(note_report["results"][0]["importerCount"], 1);

    let fenced_json = run_json(DeadExportsArgs {
        file: PathBuf::from("fenced.jsx"),
        names: vec![],
        root: Some(root),
        json: true,
        format: None,
        tsconfig: None,
    })
    .expect("dead-exports on fenced.jsx");
    let fenced_report: serde_json::Value = serde_json::from_str(&fenced_json).unwrap();
    assert_eq!(fenced_report["partial"], false);
    assert_eq!(fenced_report["results"][0]["name"], "Fenced");
    assert_eq!(fenced_report["results"][0]["importerCount"], 0);
}

#[test]
fn mdx_imports_select_impacted_checks() {
    use crate::tests::impacted_checks::{generate_impacted_checks, ImpactedChecksArgs};
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/mdx-imports"),
    );
    let run = |file: &str| {
        generate_impacted_checks(&ImpactedChecksArgs {
            files: vec![PathBuf::from(file)],
            root: root.clone(),
            config: None,
            tsconfig: None,
            base: None,
            head: None,
            changed_file: Vec::new(),
            changed_files: None,
            diff: None,
            diff_stdin: false,
            diff_command: None,
            diff_content: None,
            format: None,
            json: false,
            environment: "pre-push".to_string(),
            generic_only: false,
            skip_always: false,
            timings: false,
            diagnose_empty: false,
        })
        .expect("generate impacted-checks")
    };
    for file in ["note.jsx", "src/components/badge.astro"] {
        let report = run(file);
        let names: Vec<_> = report.checks.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, vec!["render"], "expected render check for {file}");
    }
    let fenced = run("fenced.jsx");
    assert!(
        fenced.checks.is_empty(),
        "fenced.jsx should not select render"
    );
}

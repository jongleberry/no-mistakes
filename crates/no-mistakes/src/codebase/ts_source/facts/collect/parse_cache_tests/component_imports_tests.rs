// no-mistakes-disable-file test-correspondence: covers components.rs, angular.rs, graph_files.rs, and builder_edges_symbols.rs
use super::super::{
    collect_file_facts_from_program_with_semantic, components, TsFactContext, TsFactPlan,
};
use std::path::{Path, PathBuf};

#[test]
fn component_imports_expand_and_count_importers() {
    use crate::codebase::queries::dead_exports::{run_json, DeadExportsArgs};
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/component-imports");
    let json = run_json(DeadExportsArgs {
        file: PathBuf::from("pigment.ts"),
        names: vec![],
        root: Some(root),
        json: true,
        format: None,
        tsconfig: None,
    })
    .expect("dead-exports on component-imports");
    let report: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(report["partial"], false);
    assert_eq!(report["results"][0]["name"], "tint");
    assert_eq!(report["results"][0]["importerCount"], 1);
    assert_eq!(report["results"][1]["name"], "unused");
    // Detached.vue imports this name even though no module imports the component.
    assert_eq!(report["results"][1]["importerCount"], 1);

    let gaps_root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/component-gaps");
    let gaps_json = run_json(DeadExportsArgs {
        file: PathBuf::from("sample.ts"),
        names: vec![],
        root: Some(gaps_root),
        json: true,
        format: None,
        tsconfig: None,
    })
    .expect("dead-exports on component-gaps");
    let gaps: serde_json::Value = serde_json::from_str(&gaps_json).unwrap();
    assert_eq!(gaps["partial"], true);
    let mut files: Vec<_> = gaps["incompleteFiles"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["file"].as_str().unwrap())
        .collect();
    files.sort_unstable();
    assert_eq!(files, vec!["Sketch.vue", "entry.ts"]);
}

#[test]
fn component_imports_build_graph_and_angular_assets() {
    use crate::codebase::dependencies::graph::{DepGraph, EdgeKind, GraphBuildPlan, NodeId};
    use crate::codebase::ts_resolver::TsConfig;
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/component-imports"),
    );
    let graph = DepGraph::build_with_plan(&root, &TsConfig::default(), GraphBuildPlan::all())
        .expect("build DepGraph for component-imports");
    let frame = NodeId::file(root.join("frame.ts"));
    let has_asset = |name: &str| {
        let target = NodeId::file(root.join(name));
        graph
            .dependencies_of_node(&frame)
            .into_iter()
            .flatten()
            .any(|(to, kind)| to == &target && *kind == EdgeKind::AssetImport)
    };
    assert!(has_asset("frame.html"));
    assert!(has_asset("border.scss"));
    assert!(has_asset("shade.css"));
    assert!(!has_asset("ignored.html"));
}

#[test]
fn component_script_covers_markup_branches() {
    assert!(components::script(Path::new("plain.ts"), "export const x = 1").is_none());
    let coffee = components::script(
        Path::new("Bad.vue"),
        r#"<script lang="coffee">import { a } from "./a"</script>"#,
    )
    .unwrap();
    assert!(coffee.text.trim().is_empty());
    assert!(coffee.gap.as_deref().unwrap().contains("coffee"));
    let src = components::script(
        Path::new("Ext.vue"),
        r#"<script src="./external.ts"></script>"#,
    )
    .unwrap();
    assert!(src.gap.is_none());
    assert_eq!(src.scripts, ["./external.ts"]);
    let markup = components::script(Path::new("Broken.svelte"), "<script>const x = 1").unwrap();
    assert!(markup.gap.as_deref().unwrap().contains("component markup"));
    let astro = components::script(
        Path::new("Page.astro"),
        "---\nimport A from './A.vue'\n---\n<A />",
    )
    .unwrap();
    assert!(astro.text.contains("import A from './A.vue'"));
    assert!(astro.gap.is_none());
    assert!(astro.allow_return);
}

#[test]
fn angular_resources_cover_decorator_variants() {
    let allocator = oxc_allocator::Allocator::default();
    let parse_case = |source: &str| {
        let parsed =
            oxc_parser::Parser::new(&allocator, source, oxc_span::SourceType::ts()).parse();
        collect_file_facts_from_program_with_semantic(
            Path::new("comp.ts"),
            TsFactPlan::imports(),
            &TsFactContext::default(),
            source,
            &parsed.program,
            (None, None),
            None,
        )
    };
    let ns = parse_case(
        r#"
        import * as ng from "@angular/core";
        @ng.Component({ templateUrl: "a.html", styleUrl: "single.css", styleUrls: [`./a.css`] })
        class Local {}
        @ng.Component({ templateUrl: "./b.html" })
        export default class DefaultComp {}
        "#,
    );
    assert_eq!(
        ns.angular_resources,
        vec!["a.html", "single.css", "./a.css", "./b.html"]
    );
    assert!(ns.parse_error.is_none());
    assert!(ns.component_resource_gap.is_none());

    for bad in [
        r#"import { Component } from "@angular/core"; @Component(opts) export class A {}"#,
        r#"import { Component } from "@angular/core"; @Component({ ...opts }) export class A {}"#,
        r#"import { Component } from "@angular/core"; @Component({ styleUrls: styles }) export class A {}"#,
        r#"import { Component } from "@angular/core"; @Component({ styleUrls: [...styles] }) export class A {}"#,
        r#"import { Component } from "@angular/core"; @Component({ templateUrl: "/abs.html" }) export class A {}"#,
        r#"import { Component } from "@angular/core"; @Component({ templateUrl: "builder:screen" }) export class A {}"#,
    ] {
        let facts = parse_case(bad);
        assert!(
            facts.parse_error.is_none(),
            "must not set parse_error: {bad}"
        );
        assert!(
            facts.component_resource_gap.is_some(),
            "expected component_resource_gap for: {bad}"
        );
    }
}

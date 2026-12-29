use super::{
    collect_file_facts_with_sources_and_session,
    collect_ts_facts_with_context_sources_and_session_serializing_paths, TsFactContext, TsFactPlan,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn isolated_facts_dir() -> (tempfile::TempDir, PathBuf) {
    // Copy into a unique directory so begin_parse_count cannot pick up
    // parallel tests that parse the shared ast-snippets facts fixtures.
    let dir = tempfile::tempdir().unwrap();
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/ast-snippets/ts-source/fixture/facts");
    for name in ["imports.ts", "component.tsx"] {
        std::fs::copy(src.join(name), dir.path().join(name)).expect("copy facts fixture");
    }
    let root = crate::codebase::ts_resolver::normalize_path(dir.path());
    (dir, root)
}

fn fixture(root: &Path, name: &str) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(&root.join(name))
}

fn sources_for(paths: &[PathBuf]) -> crate::codebase::ts_source::SourceStore {
    crate::codebase::ts_source::SourceStore::new(Arc::new(
        crate::codebase::ts_source::FileInventory::from_paths(paths),
    ))
}

fn collect_one(path: &Path, sources: &crate::codebase::ts_source::SourceStore, retain_parse: bool) {
    let session = crate::codebase::analysis_session::AnalysisSession::disabled();
    collect_file_facts_with_sources_and_session(
        &session,
        path,
        TsFactPlan::imports(),
        &TsFactContext::default(),
        sources,
        retain_parse,
    );
}

#[test]
fn parallel_collect_ts_facts_evicts_request_parse_cache() {
    let (_dir, root) = isolated_facts_dir();
    let files = [
        fixture(&root, "imports.ts"),
        fixture(&root, "component.tsx"),
    ];
    crate::ast::with_request_parse_cache(|| {
        let facts = super::collect_ts_facts(&files, TsFactPlan::imports());
        assert_eq!(facts.len(), 2);
        assert_eq!(
            crate::ast::request_parse_cache_len(),
            0,
            "parallel fact collection evicts per-file parse cache entries"
        );
    });
}

#[test]
fn sequential_batch_evicts_after_serial_files_loop() {
    let (_dir, root) = isolated_facts_dir();
    let files = [
        fixture(&root, "imports.ts"),
        fixture(&root, "component.tsx"),
    ];
    let sources = sources_for(&files);
    let session = crate::codebase::analysis_session::AnalysisSession::disabled();
    crate::ast::with_request_parse_cache(|| {
        let facts = collect_ts_facts_with_context_sources_and_session_serializing_paths(
            &session,
            &files,
            TsFactPlan::imports(),
            &TsFactContext::default(),
            &sources,
            &files,
        );
        assert_eq!(facts.len(), 2);
        assert_eq!(crate::ast::request_parse_cache_len(), 0);
    });
}

#[test]
fn sequential_same_path_reuses_parse_until_evicted() {
    let (_dir, root) = isolated_facts_dir();
    let path = fixture(&root, "imports.ts");
    let sources = sources_for(std::slice::from_ref(&path));

    crate::ast::begin_parse_count(&root);
    crate::ast::with_request_parse_cache(|| {
        collect_one(&path, &sources, true);
        assert_eq!(crate::ast::request_parse_cache_len(), 1);
        collect_one(&path, &sources, true);
        assert_eq!(crate::ast::request_parse_cache_len(), 1);
    });
    let counts = crate::ast::finish_parse_count(&root);
    assert_eq!(counts.get(&path), Some(&1), "{counts:#?}");

    crate::ast::begin_parse_count(&root);
    crate::ast::with_request_parse_cache(|| {
        collect_one(&path, &sources, true);
        crate::ast::evict_request_parse_cache_path(&path);
        assert_eq!(crate::ast::request_parse_cache_len(), 0);
        collect_one(&path, &sources, true);
        assert_eq!(crate::ast::request_parse_cache_len(), 1);
    });
    let counts = crate::ast::finish_parse_count(&root);
    assert_eq!(
        counts.get(&path),
        Some(&2),
        "evicting after the first collect forces a second physical parse: {counts:#?}"
    );
}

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
    assert_eq!(report["results"][1]["importerCount"], 0);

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
    let html = NodeId::file(root.join("frame.html"));
    let scss = NodeId::file(root.join("border.scss"));
    let css = NodeId::file(root.join("shade.css"));
    let ignored = NodeId::file(root.join("ignored.html"));
    let has_asset = |target: &NodeId| {
        graph
            .dependencies_of_node(&frame)
            .into_iter()
            .flatten()
            .any(|(to, kind)| to == target && *kind == EdgeKind::AssetImport)
    };
    assert!(has_asset(&html));
    assert!(has_asset(&scss));
    assert!(has_asset(&css));
    assert!(!has_asset(&ignored));
}

#[test]
fn component_script_covers_markup_branches() {
    assert!(super::components::script(Path::new("plain.ts"), "export const x = 1").is_none());
    let (coffee, err) = super::components::script(
        Path::new("Bad.vue"),
        r#"<script lang="coffee">import { a } from "./a"</script>"#,
    )
    .unwrap();
    assert!(coffee.trim().is_empty());
    assert!(err.as_deref().unwrap().contains("coffee"));

    let (_, src_err) = super::components::script(
        Path::new("Ext.vue"),
        r#"<script src="./external.ts"></script>"#,
    )
    .unwrap();
    assert_eq!(src_err.as_deref(), Some("external component script"));

    let (_, markup_err) =
        super::components::script(Path::new("Broken.svelte"), "<script>const x = 1").unwrap();
    assert!(markup_err.as_deref().unwrap().contains("component markup"));

    let (astro, astro_err) = super::components::script(
        Path::new("Page.astro"),
        "---\nimport A from './A.vue'\n---\n<A />",
    )
    .unwrap();
    assert!(astro.contains("import A from './A.vue'"));
    assert!(astro_err.is_none());
}

#[test]
fn angular_resources_cover_decorator_variants() {
    let allocator = oxc_allocator::Allocator::default();
    let parse_case = |source: &str| {
        let parsed =
            oxc_parser::Parser::new(&allocator, source, oxc_span::SourceType::ts()).parse();
        super::collect_file_facts_from_program_with_semantic(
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
        @ng.Component({ templateUrl: "./a.html", styleUrls: [`./a.css`] })
        class Local {}
        @ng.Component({ templateUrl: "./b.html" })
        export default class DefaultComp {}
        "#,
    );
    assert_eq!(
        ns.angular_resources,
        vec!["./a.html", "./a.css", "./b.html"]
    );
    assert!(ns.parse_error.is_none());

    for bad in [
        r#"import { Component } from "@angular/core"; @Component(opts) export class A {}"#,
        r#"import { Component } from "@angular/core"; @Component({ ...opts }) export class A {}"#,
        r#"import { Component } from "@angular/core"; @Component({ styleUrls: styles }) export class A {}"#,
        r#"import { Component } from "@angular/core"; @Component({ styleUrls: [...styles] }) export class A {}"#,
        r#"import { Component } from "@angular/core"; @Component({ templateUrl: "abs.html" }) export class A {}"#,
    ] {
        let facts = parse_case(bad);
        assert!(facts.parse_error.is_some(), "expected gap for: {bad}");
    }
}

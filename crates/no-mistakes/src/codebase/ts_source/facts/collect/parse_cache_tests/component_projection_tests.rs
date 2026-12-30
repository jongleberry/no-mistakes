// no-mistakes-disable-file test-correspondence: covers components/script.rs and collect/file.rs component gap routing
use std::path::{Path, PathBuf};

fn fixture_root(name: &str) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases")
            .join(name),
    )
}

#[test]
fn component_script_projection_handles_types_jsx_and_syntax_errors() {
    use super::super::components;

    let astro = components::script(
        Path::new("Page.astro"),
        r#"---
return Astro.redirect("/next");
---
<script type="application/ld+json">{"@type":"WebPage"}</script>
<script type="module">export const ok = true;</script>"#,
    )
    .unwrap();
    assert!(astro.allow_return);
    assert!(astro.gap.is_none());
    assert!(!astro.text.contains("WebPage"));
    assert!(astro.text.contains("export const ok = true;"));

    let tsx = components::script(
        Path::new("Tag.vue"),
        r#"<script lang="tsx">export const tag = <span />;</script>"#,
    )
    .unwrap();
    assert!(tsx.jsx);
    assert!(tsx.gap.is_none());
    assert!(tsx.text.contains("<span />"));

    let jsx = components::script(
        Path::new("Badge.vue"),
        r#"<script lang="jsx">export const badge = <b />;</script>"#,
    )
    .unwrap();
    assert!(jsx.jsx);
    assert!(jsx.gap.is_none());
    assert!(jsx.text.contains("<b />"));

    // Verify empty external script still produces a gap.
    let ext =
        components::script(Path::new("Ext.vue"), r#"<script src="./a.ts"></script>"#).unwrap();
    assert_eq!(ext.gap.as_deref(), Some("external component script"));

    // A script syntax error in a component lands in component_resource_gap, never parse_error.
    let bad_path = fixture_root("component-script-syntax-error").join("Bad.vue");
    let sources = crate::codebase::ts_source::SourceStore::new(std::sync::Arc::new(
        crate::codebase::ts_source::FileInventory::from_paths(std::slice::from_ref(&bad_path)),
    ));
    let session = crate::codebase::analysis_session::AnalysisSession::disabled();
    let facts = super::super::collect_file_facts_with_sources_and_session(
        &session,
        &bad_path,
        super::super::TsFactPlan::imports(),
        &super::super::TsFactContext::default(),
        &sources,
        false,
    )
    .unwrap();
    assert!(facts.parse_error.is_none(), "{:?}", facts.parse_error);
    assert!(
        facts.component_resource_gap.is_some(),
        "expected component_resource_gap for component syntax error"
    );
}

#[test]
fn importers_with_tests_matches_direct_importers_and_diagnostics() {
    use crate::codebase::queries::importers::{run_json, ImportersArgs};

    let run = |root: PathBuf, file: &str, tests: bool| -> serde_json::Value {
        let json = run_json(ImportersArgs {
            file: PathBuf::from(file),
            tests,
            root: Some(root),
            tsconfig: None,
            format: None,
            json: true,
        })
        .expect("importers run_json");
        serde_json::from_str(&json).unwrap()
    };

    let alias_root = fixture_root("component-alias-and-routes");
    let plain = run(alias_root.clone(), "src/pigment.ts", false);
    let with_tests = run(alias_root, "src/pigment.ts", true);
    assert_eq!(with_tests["directImporters"], plain["directImporters"]);
    assert_eq!(with_tests["dependentsCount"], plain["dependentsCount"]);
    assert!(
        plain["directImporters"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == "src/components/Panel.vue"),
        "expected src/components/Panel.vue in {plain}"
    );
    assert!(
        with_tests["testImpact"]["tests"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == "src/display.test.ts"),
        "expected src/display.test.ts in {with_tests}"
    );

    let gaps_root = fixture_root("component-gaps");
    let gaps_plain = run(gaps_root.clone(), "sample.ts", false);
    let gaps_tests = run(gaps_root, "sample.ts", true);
    assert_eq!(gaps_tests["partial"], gaps_plain["partial"]);
    assert_eq!(gaps_tests["incompleteFiles"], gaps_plain["incompleteFiles"]);
    assert_eq!(gaps_plain["partial"], true);
}

#[test]
fn fallback_lookup_forwards_playwright_imports_companion_plans_and_production_imports() {
    use crate::codebase::dependencies::graph::{FallbackTsFactLookup, TsFactLookup};
    use crate::codebase::ts_source::facts::{TsFactMap, TsFileFacts};
    use std::sync::Arc;

    struct Primary {
        facts: TsFactMap,
        files: Vec<PathBuf>,
        imports: crate::codebase::import_lookup::PreparedImportParts,
        plans: Vec<Arc<crate::codebase::check_facts::PreparedCompanionImportPlan>>,
    }
    impl TsFactLookup for Primary {
        fn get_ts_facts(&self, path: &Path) -> Option<&TsFileFacts> {
            self.facts.get(path)
        }
        fn graph_files(&self) -> Option<&[PathBuf]> {
            Some(&self.files)
        }
        fn playwright_imports(
            &self,
        ) -> Option<crate::codebase::import_lookup::PreparedImportParts> {
            Some(self.imports.clone())
        }
        fn companion_import_plans(
            &self,
        ) -> &[Arc<crate::codebase::check_facts::PreparedCompanionImportPlan>] {
            &self.plans
        }
    }

    let path = PathBuf::from("/repo/entry.ts");
    let files = vec![path.clone()];
    let visible: crate::fx::PathSet = files.iter().cloned().collect();
    let empty = TsFactMap::default();
    let primary = Primary {
        facts: TsFactMap::from([(path.clone(), TsFileFacts::default())]),
        files: files.clone(),
        imports: (
            None,
            Arc::new(crate::codebase::workspace_resolution::IndexedWorkspaceMap::default()),
        ),
        plans: vec![],
    };
    let wrapped = FallbackTsFactLookup::new(&primary, &empty, false, &files, &visible);
    assert!(wrapped.playwright_imports().is_some());
    assert_eq!(wrapped.companion_import_plans().len(), 0);
    assert!(wrapped.get_production_imports(&path).is_some());
}

#[test]
fn adjacent_component_scripts_keep_both_imports_and_offsets() {
    use super::super::components;
    use crate::codebase::queries::importers::{run_json, ImportersArgs};

    for (name, src) in [
        (
            "VueAdjacent.vue",
            r#"<script>import { a } from "./a"</script><script setup>import { b } from "./b"</script>"#,
        ),
        (
            "VueComment.vue",
            r#"<script>import { a } from "./a" // c</script><script setup>import { b } from "./b"</script>"#,
        ),
        (
            "SvelteComment.svelte",
            r#"<script context="module">import { a } from "./a" // c</script><script>import { b } from "./b"</script>"#,
        ),
        (
            "AstroComment.astro",
            r#"<script>import { a } from "./a" // c</script><script>import { b } from "./b"</script>"#,
        ),
    ] {
        let proj = components::script(Path::new(name), src).expect("script projection");
        assert!(proj.gap.is_none(), "{name}: {:?}", proj.gap);
        assert_eq!(proj.text.len(), src.len(), "{name}: byte length changed");
        assert_eq!(
            proj.text.bytes().filter(|&b| b == b'\n').count(),
            src.bytes().filter(|&b| b == b'\n').count(),
            "{name}: line count changed"
        );
        let a_pos = src.find("import { a }").unwrap();
        let b_pos = src.find("import { b }").unwrap();
        assert_eq!(proj.text.find("import { a }"), Some(a_pos), "{name}");
        assert_eq!(proj.text.find("import { b }"), Some(b_pos), "{name}");
    }

    let root = fixture_root("component-adjacent-scripts");
    for target in ["a.ts", "b.ts"] {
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
        let importers: Vec<&str> = report["directImporters"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|v| v.as_str())
            .collect();
        for expected in [
            "AstroComment.astro",
            "SvelteComment.svelte",
            "VueAdjacent.vue",
            "VueComment.vue",
        ] {
            assert!(
                importers.contains(&expected),
                "{target}: missing {expected} in {report}"
            );
        }
    }
}

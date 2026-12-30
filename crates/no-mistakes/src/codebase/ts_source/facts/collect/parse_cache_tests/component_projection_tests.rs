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
    assert!(!astro.text.contains("export const ok = true;"));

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

    // Resolution belongs to the graph, after the projection.
    let ext =
        components::script(Path::new("Ext.vue"), r#"<script src="./a.ts"></script>"#).unwrap();
    assert!(ext.gap.is_none());
    assert_eq!(ext.scripts, ["./a.ts"]);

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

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

    // Verify self-closing external script still produces a gap.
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

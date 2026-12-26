use super::{
    normalized_slash_path, GraphBuildPlan, GraphFiles, TemplatePathIndex, TemplatePrefixTarget,
};
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::dependencies::SharedTraversalContext;
use std::path::{Path, PathBuf};

#[test]
fn template_path_index_binary_searches_visible_and_indexable_prefixes() {
    let files = GraphFiles::from_files(vec![
        PathBuf::from("/r/src/ui/button.tsx"),
        PathBuf::from("/r/src/content/hello.mdx"),
        PathBuf::from("/r/src/app.ts"),
    ]);
    let index = TemplatePathIndex::new(&files);
    assert!(index.has_visible_prefix("/r/src/content/", "/r/src/app.ts"));
    assert!(!index.has_indexable_prefix("/r/src/content/", "/r/src/app.ts"));
    assert!(index.has_indexable_prefix("/r/src/ui/", "/r/src/app.ts"));
    assert!(!index.has_visible_prefix("/r/src/ui/", "/r/src/ui/button.tsx"));
    assert!(!index.has_visible_prefix("/r/missing/", "/r/src/app.ts"));
}

#[test]
fn graph_import_resolver_maps_template_aliases_into_tracked_skipped_folders() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/imported-skipped-template-alias/fixture");
    let copy = crate::test_support::materialize_saved_fixture(&source);
    let root = crate::codebase::ts_resolver::normalize_path(&copy.path().canonicalize().unwrap());
    crate::test_support::git_init(&root);
    crate::test_support::git_add_all(&root);

    let mut shared = SharedTraversalContext::prepare_with_session(
        root.clone(),
        None,
        None,
        GraphBuildPlan::all(),
        AnalysisSession::new(None),
    )
    .unwrap();
    shared.ensure_facts().unwrap();

    let expected_prefixes = vec![
        normalized_slash_path(&root.join("src/fixtures/button.tsx")),
        format!("{}/", normalized_slash_path(&root.join("src/fixtures/icons"))),
    ];
    let registry = root.join("src/registry.ts");
    let catchall_registry = root.join("catchall/registry.ts");

    let graph = shared.graph_shared().unwrap();
    assert_eq!(
        graph.template_prefix_target(&registry, "@widgets/"),
        Some(&TemplatePrefixTarget::Prefixes {
            prefixes: expected_prefixes.clone(),
            package_dir: None,
            fallback_all: false,
        })
    );
    assert_eq!(
        graph.template_prefix_target(&catchall_registry, "/plugins/"),
        Some(&TemplatePrefixTarget::Undeclared)
    );

    let ordinary = shared.ordinary_graph_shared().unwrap();
    assert_eq!(
        ordinary.template_prefix_target(&registry, "@widgets/"),
        Some(&TemplatePrefixTarget::Prefixes {
            prefixes: expected_prefixes,
            package_dir: None,
            fallback_all: true,
        })
    );
    assert_eq!(
        ordinary.template_prefix_target(&catchall_registry, "/plugins/"),
        Some(&TemplatePrefixTarget::Undeclared)
    );
}

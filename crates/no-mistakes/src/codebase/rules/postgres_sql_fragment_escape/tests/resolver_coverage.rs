use super::super::modules;
use super::support::{catalog, world};
use crate::codebase::dependencies::extract::ImportKind;
use crate::codebase::dependencies::graph::{test_support::merge_import_target, ImportTarget};

#[test]
fn declare_module_skips_a_truncated_declaration() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-sql-fragment-escape/fixtures/ambient-module-spelling/truncated.d.ts"
    ));
    assert!(modules::declare_module_specifiers(source).is_empty());
}

#[test]
fn fragment_resolver_distinguishes_external_and_missing_project_imports() {
    use super::super::import_resolution::{FragmentImportResolution, FragmentResolver};
    use crate::codebase::analysis_session::AnalysisSession;
    use crate::codebase::ts_resolver::TsConfigCatalog;
    use crate::codebase::workspace_resolution::IndexedWorkspaceMap;
    use std::path::Path;

    let root = Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-sql-fragment-escape/fixtures/ambient-module-spelling"
    ));
    let importer = root.join("consumer.ts");
    let files = [importer.clone()];
    let session = AnalysisSession::new(None);
    let tsconfigs = TsConfigCatalog::from_visible(root, &[], &files);
    let workspace = IndexedWorkspaceMap::default();
    let resolution = FragmentImportResolution::new(&session, &tsconfigs, &workspace, &files);

    assert_eq!(
        resolution.resolve("nospace-widget", &importer, false, ImportKind::Static),
        None
    );
    assert_eq!(
        resolution.resolve("nospace-widget", &importer, true, ImportKind::Static),
        None
    );
    assert_eq!(
        resolution.resolve("./missing", &importer, true, ImportKind::Static),
        Some(None)
    );
}

#[test]
fn ambiguous_target_can_be_probed_without_recording_a_gap() {
    let mut world = world();
    let escape = world.escape.clone();
    merge_import_target(
        &mut world.graph.import_targets,
        &escape,
        "ambiguous-widget",
        ImportTarget::Ambiguous,
    );
    let mut catalog = catalog(&world);
    assert_eq!(
        modules::module_lookup(
            Some(&world.graph),
            &catalog,
            &escape,
            "ambiguous-widget",
            ImportKind::Static,
            false
        ),
        None
    );
    assert!(catalog.take_unresolved().is_empty());
}

#[test]
fn fragment_resolver_fallback_preserves_workspace_load_kind() {
    use super::super::import_resolution::{FragmentImportResolution, FragmentResolver};
    use crate::codebase::analysis_session::AnalysisSession;
    use crate::codebase::ts_resolver::TsConfigCatalog;
    use crate::codebase::workspace_resolution::{IndexedWorkspaceMap, WorkspacePackage};
    use std::path::Path;

    let root = std::fs::canonicalize(Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-sql-fragment-escape/fixtures/import-resolution"
    )))
    .expect("saved import-resolution fixture");
    let importer = root.join("require-consumer.cjs");
    let package_root = root.join("packages/fragments");
    let import_target = package_root.join("src/columns.ts");
    let require_target = package_root.join("src/columns.cts");
    let files = [
        importer.clone(),
        import_target.clone(),
        require_target.clone(),
    ];
    let manifest: serde_json::Value = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-sql-fragment-escape/fixtures/import-resolution/packages/fragments/package.json"
    )))
    .expect("saved workspace package manifest");
    let workspace = IndexedWorkspaceMap::from_packages(vec![WorkspacePackage {
        name: "@example/fragments".to_string(),
        dir: package_root,
        entry: Some(import_target.clone()),
        exports: Some(manifest["exports"].clone()),
        imports: None,
    }]);
    let session = AnalysisSession::new(None);
    let tsconfigs = TsConfigCatalog::from_visible(&root, &[], &files);
    let resolution = FragmentImportResolution::new(&session, &tsconfigs, &workspace, &files);

    for (kind, target) in [
        (ImportKind::Static, import_target),
        (ImportKind::Require, require_target),
    ] {
        assert_eq!(
            resolution.resolve("@example/fragments", &importer, false, kind),
            Some(Some(target))
        );
    }
}

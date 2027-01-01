use super::super::modules;
use super::support::{catalog, world};
use no_mistakes_core::codebase::dependencies::extract::ImportKind;
use no_mistakes_core::codebase::dependencies::graph::{
    test_support::merge_import_target, ImportTarget,
};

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
    use no_mistakes_core::codebase::analysis_session::AnalysisSession;
    use no_mistakes_core::codebase::ts_resolver::TsConfigCatalog;
    use no_mistakes_core::codebase::workspace_resolution::IndexedWorkspaceMap;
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
    use no_mistakes_core::codebase::analysis_session::AnalysisSession;
    use no_mistakes_core::codebase::ts_resolver::TsConfigCatalog;
    use no_mistakes_core::codebase::workspace_resolution::{IndexedWorkspaceMap, WorkspacePackage};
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

#[derive(Default)]
struct CountReexports(std::sync::atomic::AtomicUsize);

impl super::super::import_resolution::FragmentResolver for CountReexports {
    fn resolve(
        &self,
        specifier: &str,
        importer: &std::path::Path,
        _explicit: bool,
        kind: ImportKind,
    ) -> Option<Option<std::path::PathBuf>> {
        match specifier {
            "./index" if kind == ImportKind::Require => Some(Some("/repo/orders/extra.ts".into())),
            "./index" => Some(Some("/repo/orders/index.ts".into())),
            "./columns" => {
                assert_eq!(importer, std::path::Path::new("/repo/orders/index.ts"));
                self.0.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                Some(Some("/repo/orders/columns.ts".into()))
            }
            _ => None,
        }
    }
}

#[test]
fn imported_visibility_traverses_each_named_hit_and_miss_once_per_scan() {
    use super::super::fragments::Catalog;
    use super::support::{assert_from, import};
    use no_mistakes_core::codebase::dependencies::extract::ImportedBindingKind;
    use rayon::prelude::*;
    use std::sync::atomic::Ordering;

    let world = world();
    let resolver = CountReexports::default();
    for scan in 1..=2 {
        let catalog = Catalog::build(&world.facts, &world.tags, None, Some(&resolver));
        let hit = import(
            "./index",
            "alias",
            "widgetColumns",
            ImportedBindingKind::Named,
        );
        let miss = import("./index", "missing", "missing", ImportedBindingKind::Named);
        (0..64).into_par_iter().for_each(|index| {
            let importer = if index % 2 == 0 {
                &world.escape
            } else {
                &world.widgets
            };
            let lookup = |binding| {
                modules::import_hit_fragments(
                    &catalog,
                    None,
                    &world.facts,
                    importer,
                    binding,
                    ImportKind::Static,
                    false,
                )
            };
            assert_from(&lookup(&hit), &world.columns, &["widgetColumns"]);
            assert!(lookup(&miss).is_empty());
        });
        // Both names follow one export-star hop, including the negative result.
        assert_eq!(resolver.0.load(Ordering::Relaxed), 2 * scan);
        let other = modules::import_hit_fragments(
            &catalog,
            None,
            &world.facts,
            &world.escape,
            &hit,
            ImportKind::Require,
            false,
        );
        assert_from(&other, &world.extra, &["widgetColumns"]);
    }
}

#[test]
fn imported_visibility_preserves_namespace_shadowing_and_importer_gaps() {
    use super::super::{fragments::Catalog, visible};
    use super::support::{assert_from, import};
    use no_mistakes_core::codebase::dependencies::extract::ImportedBindingKind;
    use std::sync::atomic::Ordering;

    let world = world();
    let resolver = CountReexports::default();
    let mut catalog = Catalog::build(&world.facts, &world.tags, None, Some(&resolver));
    let expected =
        visible::visible_all(&catalog, None, &world.facts, &world.index, &mut Vec::new());
    assert_from(
        &expected,
        &world.columns,
        &["orderColumns", "widgetColumns"],
    );
    let single_walk = resolver.0.swap(0, Ordering::Relaxed);
    assert!(single_walk > 0);
    let namespace = import("./index", "all", "*", ImportedBindingKind::Namespace);
    let missing = import("./missing", "ignored", "*", ImportedBindingKind::Namespace);
    for file in [&world.escape, &world.widgets] {
        let lookup = |binding, tag| {
            modules::import_hit_fragments(
                &catalog,
                None,
                &world.facts,
                file,
                binding,
                ImportKind::Static,
                tag,
            )
        };
        assert_eq!(lookup(&namespace, false), expected);
        assert!(lookup(&missing, file == world.escape.as_path()).is_empty());
    }
    assert_eq!(resolver.0.load(Ordering::Relaxed), single_walk);
    let gaps = catalog.take_unresolved();
    assert_eq!(gaps.len(), 1);
    assert_eq!(gaps.get(&world.widgets).unwrap().value(), "./missing");
}

#[test]
fn split_workspace_fragment_resolver_follows_main() {
    use super::super::import_resolution::{FragmentImportResolution, FragmentResolver};
    use no_mistakes_core::codebase::analysis_session::AnalysisSession;
    use no_mistakes_core::codebase::ts_resolver::TsConfigCatalog;
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/workspace-main-field/fixture/split")
        .canonicalize()
        .unwrap();
    let importer = root.join("app.tsx");
    let entry = root.join("packages/ui/index.js");
    let declaration = root.join("packages/ui/index.d.ts");
    let files = [
        importer.clone(),
        entry.clone(),
        declaration.clone(),
        root.join("tsconfig.json"),
    ];
    let session = AnalysisSession::new(None);
    let catalog = TsConfigCatalog::from_visible(&root, std::slice::from_ref(&root), &files);
    let workspace = session.workspace(&root);
    let resolver = FragmentImportResolution::new(&session, &catalog, &workspace, &files);
    assert_eq!(
        resolver.resolve("ui", &importer, true, ImportKind::Static),
        Some(Some(entry))
    );
    assert_eq!(
        resolver.resolve("ui", &importer, true, ImportKind::Type),
        Some(Some(declaration))
    );
}

#[test]
fn split_workspace_fragment_graph_follows_main() {
    use no_mistakes_core::codebase::dependencies::graph::{DepGraph, GraphBuildPlan};
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/workspace-main-field/fixture/split")
        .canonicalize()
        .unwrap();
    let config = no_mistakes_core::codebase::ts_resolver::resolve_tsconfig(None, &root).unwrap();
    let graph =
        DepGraph::build_with_plan(&root, &config, GraphBuildPlan::imports_and_workspace()).unwrap();
    let world = world();
    assert_eq!(
        modules::module_lookup(
            Some(&graph),
            &catalog(&world),
            &root.join("app.tsx"),
            "ui",
            ImportKind::Static,
            false
        ),
        Some(root.join("packages/ui/index.js"))
    );
}

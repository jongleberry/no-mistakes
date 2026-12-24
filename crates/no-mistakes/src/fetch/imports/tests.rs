use super::*;
use crate::ast;
use crate::codebase::import_lookup::ImportSources;
use crate::fetch::import_routes::{
    route_reaches_target_from_visible_with_facts_and_session, RouteTargetFacts,
};
use crate::fetch::route_analysis::PreparedImports;
use crate::fetch::ParsedFileCache;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

fn fetch_fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/fetch")
        .join(name)
        .canonicalize()
        .unwrap()
}

#[test]
fn test_collect_runtime_imports_from_program() {
    let source = r#"
        import { A, B } from './file_to_import';
        import { C } from './unused_import';
        import type { D } from './type_import';

        console.log(A, B);
    "#;

    // Sibling files exist so resolve_import returns Some.
    let path = fetch_fixture("runtime-import-resolution").join("dummy.ts");

    ast::with_program(&path, source, |program, _| {
        let mut referenced_identifiers = HashSet::new();
        referenced_identifiers.insert("A".to_string());
        referenced_identifiers.insert("B".to_string());

        let imports = collect_runtime_imports_from_program(&path, program, &referenced_identifiers);

        // We expect 1 import (the one for file_to_import) to be returned.
        // Type imports and unused imports should be filtered out.
        assert_eq!(imports.len(), 1);
        assert!(imports[0].to_string_lossy().contains("file_to_import"));
    })
    .unwrap();
}

#[test]
fn test_collect_imports_from_program() {
    let source = r#"
        import { A } from './runtime_import';
        import type { B } from './type_import';
        export { C } from './runtime_export';
        export type { D } from './type_export';
        export * from './runtime_export_all';
        export type * from './type_export_all';
    "#;

    // Sibling files exist so resolve_import returns Some.
    let path = fetch_fixture("import-program-resolution").join("dummy.ts");

    let mut import_cache = HashMap::new();

    ast::with_program(&path, source, |program, _| {
        let imports = collect_imports_from_program(&path, program, &mut import_cache);

        assert_eq!(imports.len(), 3);

        let import_strs: Vec<_> = imports
            .iter()
            .map(|p| p.to_string_lossy().to_string())
            .collect();
        assert!(import_strs.iter().any(|s| s.contains("runtime_import")));
        assert!(import_strs.iter().any(|s| s.contains("runtime_export")));
        assert!(import_strs.iter().any(|s| s.contains("runtime_export_all")));

        // Test cache hit
        let cached_imports = collect_imports_from_program(&path, program, &mut import_cache);
        assert_eq!(cached_imports, imports);
    })
    .unwrap();
}

#[test]
fn test_is_import_used() {
    let source = r#"
        import './side_effect';
        import DefaultImport from './default';
        import * as NamespaceImport from './namespace';
        import { NamedImport } from './named';
        import { UnusedImport } from './unused';
        import { Used, Unused2 } from './mixed';
    "#;

    let path = std::path::PathBuf::from("dummy.ts");

    ast::with_program(&path, source, |program, _| {
        let mut referenced_identifiers = HashSet::new();
        referenced_identifiers.insert("DefaultImport".to_string());
        referenced_identifiers.insert("NamespaceImport".to_string());
        referenced_identifiers.insert("NamedImport".to_string());
        referenced_identifiers.insert("Used".to_string());

        let imports: Vec<_> = program
            .body
            .iter()
            .filter_map(|stmt| {
                if let oxc_ast::ast::Statement::ImportDeclaration(import) = stmt {
                    Some(import)
                } else {
                    None
                }
            })
            .collect();

        assert_eq!(imports.len(), 6);

        // 1. Side-effect import (no specifiers) -> always considered used
        assert!(
            is_import_used(imports[0], &referenced_identifiers),
            "Side-effect import should be used"
        );

        // 2. Default import -> used
        assert!(
            is_import_used(imports[1], &referenced_identifiers),
            "Default import should be used"
        );

        // 3. Namespace import -> used
        assert!(
            is_import_used(imports[2], &referenced_identifiers),
            "Namespace import should be used"
        );

        // 4. Named import -> used
        assert!(
            is_import_used(imports[3], &referenced_identifiers),
            "Named import should be used"
        );

        // 5. Unused import -> not used
        assert!(
            !is_import_used(imports[4], &referenced_identifiers),
            "Unused import should NOT be used"
        );

        // 6. Mixed import (one used, one unused) -> used
        assert!(
            is_import_used(imports[5], &referenced_identifiers),
            "Mixed import should be used"
        );
    })
    .unwrap();
}

#[test]
fn pass4a_ignored_import_candidate_does_not_shadow_visible_route_fallback() {
    let fixture = crate::test_support::materialize_gitignore_fixture("pass4a-shadow");
    crate::test_support::git_init(fixture.path());
    crate::test_support::git_add_all(fixture.path());
    let root = crate::codebase::ts_resolver::normalize_path(fixture.path());
    let route = root.join("fetch/nested/route.ts");
    let target = root.join("fetch/nested/target.ts");
    assert!(reaches(&root, &route, &target, &mut HashSet::new()));
}

fn reaches(root: &Path, path: &Path, target: &Path, visited: &mut HashSet<PathBuf>) -> bool {
    let paths = crate::codebase::ts_source::discover_visible_paths(root);
    let session = crate::codebase::analysis_session::AnalysisSession::disabled();
    let imports = ImportSources::from_visible(root, &paths, &session, None).unwrap();
    let lookup = imports.lookup(&session);
    let visible_files = paths.iter().cloned().collect();
    let mut facts = RouteTargetFacts {
        root,
        visited,
        parsed_files: &mut ParsedFileCache::default(),
        prepared: PreparedImports {
            visible_files: &visible_files,
            lookup: &lookup,
        },
    };
    route_reaches_target_from_visible_with_facts_and_session(&session, path, target, &mut facts)
        .unwrap()
}

#[test]
fn visible_facts_route_traversal_reaches_an_import() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/fetch/visible-facts-route-wrapper"),
    );
    let route = root.join("route.ts");
    let target = root.join("target.ts");

    assert!(reaches(&root, &route, &target, &mut HashSet::new()));
}

#[test]
fn visible_facts_route_traversal_skips_unlisted_and_visited_files() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/fetch/visible-facts-route-wrapper"),
    );
    let route = root.join("route.ts");
    let target = root.join("target.ts");

    let missing = root.join("missing.ts");
    assert!(!reaches(&root, &missing, &target, &mut HashSet::new()));

    let mut visited = HashSet::from([crate::codebase::ts_resolver::normalize_path(&route)]);
    assert!(!reaches(&root, &route, &target, &mut visited));
}

#[test]
fn collect_imports_with_sources_reuses_the_prepared_store() {
    use crate::codebase::ts_source::{FileInventory, SourceStore};
    use std::sync::Arc;

    let path = fetch_fixture("prepared-import-store").join("dummy.ts");
    let inventory = Arc::new(FileInventory::from_paths(std::slice::from_ref(&path)));
    let store = SourceStore::new(inventory);
    let mut cache = HashMap::new();

    let first = collect_imports_with_sources(&path, &mut cache, Some(&store)).unwrap();
    let reads = store.physical_read_count();
    assert_eq!(first.len(), 1);
    assert!(reads >= 1);

    cache.clear();
    let second = collect_imports_with_sources(&path, &mut cache, Some(&store)).unwrap();
    assert_eq!(second, first);
    assert_eq!(store.physical_read_count(), reads);
}

#[test]
fn fetch_imports_source_does_not_read_the_filesystem_directly() {
    let source = include_str!("../../../../no-mistakes-ts-analysis/src/fetch/imports.rs");
    assert!(!source.contains("std::fs::read_to_string"));
    assert!(source.contains("read_prepared_or_open"));
}

use super::super::*;

#[test]
fn ignored_pnpm_manifest_does_not_override_visible_package_workspaces() {
    let fixture = crate::test_support::materialize_gitignore_fixture("workspace-ignored-pnpm");

    let workspace = load(fixture.path()).unwrap();

    assert_eq!(workspace.packages.len(), 1);
    assert_eq!(workspace.packages[0].name, "@fixture/visible-npm");
}

use crate::codebase::workspace_resolution::WorkspaceLoadKind;
use std::collections::HashSet;

fn saved_case(name: &str) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis")
            .join(name)
            .join("fixture"),
    )
}

#[test]
fn root_package_loads_imports_and_self_exports_without_polluting_packages() {
    let root = saved_case("ts-root-package-imports");
    let files = crate::codebase::ts_source::discover_visible_paths(&root);
    let visible: HashSet<PathBuf> = files.iter().map(|p| normalize_path(p)).collect();
    let indexed = load_indexed_from_files(&root, &files).unwrap();

    assert!(indexed.packages.is_empty());
    assert!(indexed.has_resolvable_packages());
    let root_pkg = indexed.root_package.as_ref().unwrap();
    assert_eq!(root_pkg.name, "single-pkg");
    assert_eq!(root_pkg.entry, Some(root.join("src/index.ts")));

    let importer = root.join("src/entry.ts");
    assert_eq!(
        indexed.resolve_specifier_from_file_visible("#utils/helper", &importer, &visible),
        Some(root.join("src/utils/helper.ts"))
    );
    assert_eq!(
        indexed.resolve_specifier_from_file_visible("single-pkg", &importer, &visible),
        Some(root.join("src/index.ts"))
    );
    assert_eq!(
        indexed.resolve_specifier_from_file_visible("single-pkg/sub", &importer, &visible),
        Some(root.join("src/sub.ts"))
    );
    assert!(indexed.recognizes_specifier_from("#missing", &importer));
    assert!(indexed.recognizes_specifier_from("single-pkg/missing", &importer));
    assert!(indexed.imports_external_package("#ext", &importer, WorkspaceLoadKind::Import));
    assert!(!indexed.imports_external_package("#missing", &importer, WorkspaceLoadKind::Import));

    let map = WorkspaceMap::clone(&indexed);
    assert!(map.has_resolvable_packages());
    assert_eq!(
        map.resolve_specifier_from_file_visible("#utils/helper", &importer, &visible),
        Some(root.join("src/utils/helper.ts"))
    );
    assert_eq!(
        map.resolve_specifier_from_file_visible("single-pkg/sub", &importer, &visible),
        Some(root.join("src/sub.ts"))
    );
    assert!(map.recognizes_specifier_from("single-pkg", &importer));
    assert!(map.recognizes_specifier_from("#utils/helper", &importer));
    assert_eq!(
        map.resolve_specifier_from_file_visible("no-such-pkg", &importer, &visible),
        None
    );
}

#[test]
fn nested_non_workspace_manifest_stops_root_package_fallback() {
    let root = saved_case("ts-root-package-nested-boundary");
    let files = crate::codebase::ts_source::discover_visible_paths(&root);
    let visible: HashSet<PathBuf> = files.iter().map(|p| normalize_path(p)).collect();
    let indexed = load_indexed_from_files(&root, &files).unwrap();
    let map = WorkspaceMap::clone(&indexed);

    let root_entry = root.join("src/root-entry.ts");
    let nested_entry = root.join("nested/src/app.ts");
    let empty_entry = root.join("nested-empty/src/app.ts");

    assert_eq!(
        indexed
            .nearest_package(&root_entry)
            .map(|p| p.dir.as_path()),
        Some(root.as_path())
    );
    assert!(indexed.nearest_package(&nested_entry).is_none());
    assert!(indexed.nearest_package(&empty_entry).is_none());

    for (label, found) in [
        (
            "indexed#root",
            indexed.resolve_specifier_from_file_visible("#local", &root_entry, &visible),
        ),
        (
            "map#root",
            map.resolve_specifier_from_file_visible("#local", &root_entry, &visible),
        ),
    ] {
        assert_eq!(found, Some(root.join("src/root-local.ts")), "{label}");
    }
    for (label, importer, spec) in [
        ("indexed-nested-#local", &nested_entry, "#local"),
        ("indexed-nested-#missing", &nested_entry, "#missing"),
        ("indexed-nested-self", &nested_entry, "root-pkg/sub"),
        ("indexed-empty-#local", &empty_entry, "#local"),
        ("indexed-empty-self", &empty_entry, "root-pkg"),
    ] {
        assert_eq!(
            indexed.resolve_specifier_from_file_visible(spec, importer, &visible),
            None,
            "{label}"
        );
        assert!(
            !indexed.recognizes_specifier_from(spec, importer),
            "{label}"
        );
        assert_eq!(
            map.resolve_specifier_from_file_visible(spec, importer, &visible),
            None,
            "{label}"
        );
        assert!(!map.recognizes_specifier_from(spec, importer), "{label}");
    }
}

#[test]
fn root_package_without_exports_or_imports_is_not_registered() {
    let root = saved_case("ts-root-package-no-exports");
    let files = crate::codebase::ts_source::discover_visible_paths(&root);
    let visible: HashSet<PathBuf> = files.iter().map(|p| normalize_path(p)).collect();
    let indexed = load_indexed_from_files(&root, &files).unwrap();
    let importer = root.join("src/entry.ts");

    assert!(indexed.packages.is_empty());
    assert!(indexed.root_package.is_none());
    assert!(!indexed.has_resolvable_packages());
    assert!(!indexed.recognizes_specifier_from("no-exports-pkg", &importer));
    assert_eq!(
        indexed.resolve_specifier_from_file_visible("no-exports-pkg", &importer, &visible),
        None
    );
}

#[test]
fn root_package_monorepo_scopes_self_refs_to_root_and_projects_reverse() {
    let root = saved_case("ts-root-package-monorepo-parity");
    let files = crate::codebase::ts_source::discover_visible_paths(&root);
    let visible: HashSet<PathBuf> = files.iter().map(|p| normalize_path(p)).collect();
    let indexed = load_indexed_from_files(&root, &files).unwrap();

    assert_eq!(indexed.packages.len(), 1);
    assert_eq!(indexed.packages[0].name, "@mono/app");
    assert_eq!(indexed.root_package.as_ref().unwrap().name, "mono-root");

    let root_entry = root.join("src/entry.ts");
    let app_entry = root.join("packages/app/src/index.ts");
    assert_eq!(
        indexed.resolve_specifier_from_file_visible("#root", &root_entry, &visible),
        Some(root.join("src/root.ts"))
    );
    assert_eq!(
        indexed.resolve_specifier_from_file_visible("mono-root/root", &root_entry, &visible),
        Some(root.join("src/root.ts"))
    );
    assert_eq!(
        indexed.resolve_specifier_from_file_visible("#root", &app_entry, &visible),
        None
    );
    assert_eq!(
        indexed.resolve_specifier_from_file_visible("mono-root/root", &app_entry, &visible),
        None
    );

    let reverse_root = WorkspacePackage {
        name: "mono-root".to_string(),
        dir: root.clone(),
        entry: Some(root.join("src/root.ts")),
        exports: Some(
            serde_json::json!({ ".": "./src/root.ts", "./sub": { "require": "./src/root.ts" } }),
        ),
        imports: Some(serde_json::json!({ "#self": "mono-root/sub" })),
    };
    let with_rev = std::sync::Arc::new(
        indexed
            .clone()
            .with_reverse_root_package(Some(reverse_root.clone())),
    );
    let rev = with_rev.for_reverse_queries();
    assert_eq!(
        rev.root_package.as_ref().unwrap().entry,
        Some(root.join("src/root.ts"))
    );
    assert_eq!(
        rev.resolve_created_require_redirect_from_file_visible("#self", &root_entry, &visible),
        Some(root.join("src/root.ts"))
    );
    assert!(!rev.imports_external_package("#self", &root_entry, WorkspaceLoadKind::Require));

    let with_root_only =
        WorkspaceMap::from_packages(Vec::new()).with_root_package(Some(reverse_root));
    assert!(with_root_only.has_resolvable_packages());
}

#[test]
fn ignored_root_package_is_not_automatic_workspace_metadata() {
    let fixture =
        crate::test_support::materialize_gitignore_fixture("workspace-ignored-root-package");
    let files = crate::codebase::ts_source::discover_visible_paths(fixture.path());

    assert!(load_from_files(fixture.path(), &files)
        .unwrap()
        .packages
        .is_empty());
    assert!(load_root_package_from_files(fixture.path(), &files)
        .unwrap()
        .is_none());
}

#[test]
fn tracked_ignored_root_package_remains_workspace_metadata() {
    let fixture =
        crate::test_support::materialize_gitignore_fixture("workspace-ignored-root-package");
    crate::test_support::git_init(fixture.path());
    crate::test_support::git_add_all(fixture.path());
    crate::test_support::git_add_force(fixture.path(), &["package.json"]);
    let files = crate::codebase::ts_source::discover_visible_paths(fixture.path());

    let workspace = load_from_files(fixture.path(), &files).unwrap();
    let root_package = load_root_package_from_files(fixture.path(), &files)
        .unwrap()
        .expect("tracked root package remains visible");

    assert_eq!(workspace.packages.len(), 1);
    assert_eq!(workspace.packages[0].name, "@fixture/app");
    assert_eq!(root_package.name, "@fixture/root");
}

#[test]
fn pass4a_ignored_workspace_candidates_do_not_shadow_visible_entry_and_subpath_fallbacks() {
    let fixture = crate::test_support::materialize_gitignore_fixture("pass4a-shadow");
    crate::test_support::git_init(fixture.path());
    crate::test_support::git_add_all(fixture.path());
    let root = normalize_path(fixture.path());
    let files = crate::codebase::ts_source::discover_visible_paths(&root);
    let visible_files: std::collections::HashSet<PathBuf> = files.iter().cloned().collect();

    let workspace = load_from_files(&root, &files).unwrap();
    let indexed_workspace = load_indexed_from_files(&root, &files).unwrap();
    let package = workspace
        .packages
        .iter()
        .find(|package| package.name == "@fixture/pkg")
        .unwrap();

    assert_eq!(package.entry, Some(root.join("packages/pkg/src/main.ts")));
    assert_eq!(
        workspace.resolve_specifier_from_visible("@fixture/pkg/feature", &visible_files),
        Some(root.join("packages/pkg/src/feature.ts"))
    );
    let importing_file = root.join("packages/pkg/src/main.ts");
    assert!(workspace.recognizes_specifier_from("@fixture/pkg", &importing_file));
    assert!(workspace.recognizes_specifier_from("@fixture/pkg/ignored", &importing_file));
    assert!(workspace.recognizes_specifier_from("#module", &importing_file));
    assert!(!workspace.recognizes_specifier_from("#missing", &importing_file));
    assert!(!workspace.recognizes_specifier_from("external-package", &importing_file));
    assert!(indexed_workspace.recognizes_specifier_from("#module", &importing_file));
    assert!(!indexed_workspace.recognizes_specifier_from("#missing", &importing_file));
}

#[test]
fn require_root_reuses_visible_source_fallback_for_an_unbuilt_export() {
    let fixture = crate::test_support::materialize_gitignore_fixture("require-entry-fallback");
    let root = normalize_path(fixture.path());
    let files = crate::codebase::ts_source::discover_visible_paths(&root);
    let visible_files: std::collections::HashSet<PathBuf> = files.iter().cloned().collect();
    let workspace = load_indexed_from_files(&root, &files).unwrap();
    let source = root.join("packages/api/src/index.cjs");

    for load in [
        crate::codebase::workspace_resolution::WorkspaceLoadKind::Import,
        crate::codebase::workspace_resolution::WorkspaceLoadKind::Require,
    ] {
        assert_eq!(
            workspace.resolve_specifier_from_visible_for_load("@fixture/api", &visible_files, load),
            Some(source.clone()),
            "{load:?}"
        );
    }
}

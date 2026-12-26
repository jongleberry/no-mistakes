use super::*;
use crate::codebase::workspace_resolution::{
    package_name_and_subpath, resolve_export_subpath, try_resolve,
};
use tempfile::TempDir;
mod extra;
mod pnpm_include;
mod resolution;
mod visibility;

mod type_versions {
    use super::super::load_indexed_from_files;
    use crate::codebase::ts_source::discover_visible_paths;
    use crate::codebase::workspace_resolution::{TypeVersions, WorkspaceLoadKind};
    use no_mistakes_ts_analysis::source_access::{
        JsonParseOutcome, SourceAccess, SourceReadOutcome,
    };
    use std::collections::HashSet;
    use std::path::{Path, PathBuf};
    use std::sync::Arc;

    struct InstalledCompiler(PathBuf, std::sync::Mutex<HashSet<PathBuf>>);

    impl SourceAccess for InstalledCompiler {
        fn read_path(&self, path: &Path) -> SourceReadOutcome {
            std::fs::read_to_string(path)
                .map(Arc::from)
                .map_err(Arc::new)
        }

        fn read_source_path(&self, path: &Path) -> SourceReadOutcome {
            self.read_path(path)
        }

        fn parse_json_path(&self, path: &Path) -> JsonParseOutcome {
            assert!(
                self.1.lock().unwrap().insert(path.to_owned()),
                "repeated probe: {path:?}"
            );
            let file = if path == self.0.join("node_modules/typescript/package.json") {
                "legacy-compiler.json"
            } else if path == self.0.join("modules/node_modules/typescript/package.json") {
                "compiler.json"
            } else {
                return Err(no_mistakes_ts_analysis::source_access::JsonLoadError::Io(
                    Arc::new(std::io::ErrorKind::NotFound.into()),
                ));
            };
            let manifest = self.read_path(&self.0.join(file)).unwrap();
            Ok(Arc::new(serde_json::from_str(&manifest).unwrap()))
        }
    }

    #[test]
    fn installed_consumer_compiler_selects_a_declaration_without_changing_runtime_loads() {
        let root = crate::codebase::ts_resolver::normalize_path(&super::saved_workspace_fixture(
            "types-versions-nested",
        ));
        let files = discover_visible_paths(&root);
        let map = load_indexed_from_files(&root, &files).unwrap();
        let visible: HashSet<_> = files.into_iter().collect();
        let sources = InstalledCompiler(root.clone(), Default::default());
        let dir = root.join("modules/reef");
        let manifest = sources.read_path(&dir.join("package.json")).unwrap();
        let mut versions = TypeVersions::default();
        versions.add_package(&dir, &serde_json::from_str(&manifest).unwrap());
        let consumer = root.join("modules/tide");
        let sibling = consumer.join("src");
        let outside = root.parent().unwrap();
        let directories = [sibling.as_path(), &consumer, &sibling, outside];
        versions.add_consumer_chains(&root, directories.into_iter(), &sources);
        assert_eq!(sources.1.lock().unwrap().len(), 4);
        let map = map.with_type_versions(versions);
        let reader = consumer.join("reader.ts");
        assert_eq!(
            map.resolve_specifier_from_file_visible_for_load(
                "reef",
                &root.join("reader.test.ts"),
                &visible,
                WorkspaceLoadKind::Type,
            ),
            Some(dir.join("index.d.ts"))
        );
        let resolve = |kind| {
            map.resolve_specifier_from_file_visible_for_load("reef", &reader, &visible, kind)
        };
        assert_eq!(
            resolve(WorkspaceLoadKind::Type),
            Some(dir.join("modern/index.d.ts"))
        );
        assert_eq!(
            resolve(WorkspaceLoadKind::Import),
            Some(dir.join("index.d.ts"))
        );
        assert!(map.version_candidates(&reader, "reef").is_empty());
    }
}

fn workspace_case(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis")
        .join(name)
        .join("fixture")
}

fn saved_workspace_fixture(name: &str) -> PathBuf {
    crate::test_support::fixture_root("workspaces").join(name)
}

fn materialize_workspace_fixture(name: &str) -> TempDir {
    crate::test_support::materialize_saved_fixture(&saved_workspace_fixture(name))
}

fn resolve_entry(dir: &Path, pkg: &PackageJson) -> Option<PathBuf> {
    resolve_entry_with_visibility(dir, pkg, None)
}

// ── load with no package.json ─────────────────────────────────────────

#[test]
fn no_package_json_returns_empty() {
    let dir = materialize_workspace_fixture("no-package-json");
    let map = load(dir.path()).unwrap();
    assert!(map.packages.is_empty());
}

#[test]
fn invalid_workspace_glob_returns_no_dirs() {
    let map = load(&workspace_case("workspaces-invalid-glob")).unwrap();

    assert!(map.packages.is_empty());
}

// ── load with workspaces as array ─────────────────────────────────────

#[test]
fn loads_workspace_array() {
    let root = workspace_case("workspaces-array");

    let map = load(&root).unwrap();
    assert_eq!(map.packages.len(), 1);
    assert_eq!(map.packages[0].name, "@x/api");
    assert!(map.packages[0].entry.is_some());
}

// ── load with workspaces as object ────────────────────────────────────

#[test]
fn loads_workspace_object_form() {
    let root = workspace_case("workspaces-object-form");

    let map = load(&root).unwrap();
    assert_eq!(map.packages.len(), 1);
    assert_eq!(map.packages[0].name, "@x/web");
}

#[test]
fn loads_pnpm_workspace_yaml_when_package_json_has_no_workspaces() {
    let root = workspace_case("workspaces-pnpm-yaml");

    let map = load(&root).unwrap();
    assert_eq!(map.packages.len(), 1);
    assert_eq!(map.packages[0].name, "@x/api");
}

#[test]
fn pnpm_workspace_yaml_takes_precedence_over_package_json_workspaces() {
    let root = workspace_case("workspaces-pnpm-precedence");

    let map = load(&root).unwrap();
    assert_eq!(map.packages.len(), 1);
    assert_eq!(map.packages[0].name, "@x/pnpm");
}

#[test]
fn pnpm_workspace_without_packages_includes_direct_subdirectories() {
    let root = workspace_case("workspaces-pnpm-direct-subdirs");

    let map = load(&root).unwrap();
    assert_eq!(map.packages.len(), 1);
    assert_eq!(map.packages[0].name, "@x/api");
}

#[test]
fn pnpm_workspace_exclusion_globs_remove_loaded_packages() {
    let root = workspace_case("workspaces-pnpm-exclusion");

    let map = load(&root).unwrap();
    assert_eq!(map.packages.len(), 1);
    assert_eq!(map.packages[0].name, "@x/foo");
}

// ── Workspace package entries ─────────────────────────────────────────

#[test]
fn resolve_package_finds_by_name() {
    let dir = workspace_case("workspaces-resolve-package-by-name");
    let entry = dir.join("src/index.mts");
    let map = WorkspaceMap::from_packages(vec![WorkspacePackage {
        name: "@x/api".to_string(),
        dir,
        entry: Some(entry.clone()),
        exports: None,
        imports: None,
    }]);
    assert_eq!(map.resolve_package("@x/api"), Some(&entry));
}

#[test]
fn package_indexes_fall_back_safely_after_public_package_mutation() {
    let mut map = WorkspaceMap::from_packages(vec![
        WorkspacePackage {
            name: "@x/one".to_string(),
            dir: PathBuf::from("/repo/one"),
            entry: None,
            exports: None,
            imports: None,
        },
        WorkspacePackage {
            name: "@x/two".to_string(),
            dir: PathBuf::from("/repo/two"),
            entry: None,
            exports: None,
            imports: None,
        },
    ]);

    map.packages.swap(0, 1);
    map.packages.push(WorkspacePackage {
        name: "@x/three".to_string(),
        dir: PathBuf::from("/repo/three"),
        entry: None,
        exports: None,
        imports: None,
    });

    assert_eq!(
        map.package_by_name("@x/one").unwrap().dir,
        PathBuf::from("/repo/one")
    );
    assert_eq!(
        map.package_by_dir(Path::new("/repo/two")).unwrap().name,
        "@x/two"
    );
    assert_eq!(
        map.package_by_name("@x/three").unwrap().dir,
        PathBuf::from("/repo/three")
    );
}

#[test]
fn resolve_package_missing_returns_none() {
    let map = WorkspaceMap::default();
    assert!(map.resolve_package("@x/missing").is_none());
}

#[test]
fn package_type_uses_the_nearest_manifest_even_when_it_shadows_the_root() {
    let root = materialize_workspace_fixture("package-type-shadow");
    let files = crate::codebase::ts_source::discover_visible_paths(root.path());

    let map = load_indexed_from_files(root.path(), &files).unwrap();

    assert_eq!(
        map.package_type_for_file(&root.path().join("query.ts")),
        Some("module")
    );
    assert_eq!(
        map.package_type_for_file(&root.path().join("packages/client/query.ts")),
        None
    );
    assert_eq!(
        map.package_type_for_file(&root.path().join("packages/esm/query.ts")),
        Some("module")
    );
}

#[test]
fn non_string_package_type_does_not_drop_root_or_member_metadata() {
    let root = materialize_workspace_fixture("non-string-package-type");
    let files = crate::codebase::ts_source::discover_visible_paths(root.path());

    let map = load_indexed_from_files(root.path(), &files).unwrap();
    let member = map
        .package_by_name("@fixture/non-string-type")
        .expect("member metadata survives a non-string package type");

    let entry = root.path().join("packages/member/index.ts");
    assert_eq!(member.entry.as_deref(), Some(entry.as_path()));
    assert_eq!(
        map.package_type_for_file(&root.path().join("packages/member/index.ts")),
        None
    );
}

#[test]
fn loaded_workspace_reuses_root_dependency_metadata() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/codebase-intel/fixture");
    let files = crate::codebase::ts_source::discover_visible_paths(&root);

    let map = load_indexed_from_files(&root, &files).unwrap();

    assert_eq!(
        map.root_dependency_names(),
        &std::collections::HashSet::from(["@x/web".to_string()])
    );
}

#[test]
fn resolve_specifier_rejects_relative_and_missing_packages() {
    let map = WorkspaceMap::default();

    assert_eq!(map.resolve_specifier("./local"), None);
    assert_eq!(map.resolve_specifier("/abs"), None);
    assert_eq!(map.resolve_specifier("@missing/pkg/subpath"), None);
}

// ── entry resolution order ────────────────────────────────────────────

mod coverage_edges;
mod pnpm_reader_matrix;

mod pnpm_catalog_matrix;

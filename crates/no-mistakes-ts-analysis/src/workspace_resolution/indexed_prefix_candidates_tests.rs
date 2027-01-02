use super::NamedPrefixKind::{Directory, Exact};
use super::*;
use std::collections::{BTreeMap, HashSet};

fn fixture_dir(name: &str) -> PathBuf {
    normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/tsconfig/workspace-prefix-candidates")
            .join(name),
    )
}

fn load_package(dir: &Path) -> WorkspacePackage {
    let dir = normalize_path(dir);
    let manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.join("package.json")).unwrap()).unwrap();
    let exports = manifest.get("exports").cloned();
    let entry = manifest
        .get("main")
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned)
        .or_else(|| exports.as_ref().and_then(exports_to_entry_path))
        .map(|main| normalize_path(&dir.join(main)));
    WorkspacePackage {
        name: manifest["name"].as_str().unwrap().to_string(),
        dir,
        entry,
        exports,
        imports: manifest.get("imports").cloned(),
    }
}

fn load_populated_workspace() -> (PathBuf, IndexedWorkspaceMap) {
    let root_dir = fixture_dir("populated");
    let root = load_package(&root_dir);
    let kit = load_package(&root_dir.join("packages/kit"));
    let legacy = load_package(&root_dir.join("packages/legacy"));
    let string_exports = load_package(&root_dir.join("packages/string-exports"));
    let workspace = IndexedWorkspaceMap::new(
        WorkspaceMap::from_packages(vec![kit, legacy, string_exports])
            .with_root_package(Some(root)),
        HashSet::new(),
        BTreeMap::new(),
    );
    (root_dir, workspace)
}

fn load_clean_workspace() -> (PathBuf, IndexedWorkspaceMap) {
    let root_dir = fixture_dir("clean");
    let root = load_package(&root_dir);
    let plain = load_package(&root_dir.join("packages/plain"));
    let workspace = IndexedWorkspaceMap::new(
        WorkspaceMap::from_packages(vec![plain]).with_root_package(Some(root)),
        HashSet::new(),
        BTreeMap::new(),
    );
    (root_dir, workspace)
}

#[test]
fn exports_prefix_paths_respect_conditions_and_skip_non_object_exports() {
    let (populated, workspace) = load_populated_workspace();
    let importer = populated.join("src/app.ts");
    let kit = populated.join("packages/kit");

    assert_eq!(
        workspace.named_prefix_paths("@acme/kit/", &importer, WorkspaceLoadKind::Import, &[]),
        vec![(kit.join("src/public"), Directory, Some(kit.clone()))]
    );
    assert_eq!(
        workspace.named_prefix_paths("@acme/kit/", &importer, WorkspaceLoadKind::Require, &[]),
        vec![(kit.join("src/public-cjs"), Directory, Some(kit))]
    );
    assert!(workspace
        .named_prefix_paths("@acme/legacy/", &importer, WorkspaceLoadKind::Import, &[])
        .is_empty());
    assert!(workspace
        .named_prefix_paths(
            "@acme/string-exports/",
            &importer,
            WorkspaceLoadKind::Import,
            &[],
        )
        .is_empty());

    let (clean, clean_workspace) = load_clean_workspace();
    let clean_importer = clean.join("src/app.ts");
    assert!(clean_workspace
        .named_prefix_paths(
            "@acme/plain/",
            &clean_importer,
            WorkspaceLoadKind::Import,
            &[],
        )
        .is_empty());
}

#[test]
fn imports_prefix_paths_resolve_redirects_and_skip_unmatched_or_external_entries() {
    let (populated, workspace) = load_populated_workspace();
    let importer = populated.join("src/app.ts");
    let kit = populated.join("packages/kit");
    let legacy = populated.join("packages/legacy");

    let mut import_paths =
        workspace.named_prefix_paths("#widgets/", &importer, WorkspaceLoadKind::Import, &[]);
    import_paths.sort();
    let mut expected_import = vec![
        (populated.join("src/local"), Directory, None),
        (populated.join("src/ui"), Directory, Some(populated.clone())),
        (legacy.join("src"), Directory, Some(legacy.clone())),
        (kit.join("src/public"), Directory, Some(kit.clone())),
        (kit.join("src/index.ts"), Exact, Some(kit.clone())),
        (kit.join("src/index.ts"), Exact, Some(kit.clone())),
    ];
    expected_import.sort();
    assert_eq!(import_paths, expected_import);

    let mut require_paths =
        workspace.named_prefix_paths("#widgets/", &importer, WorkspaceLoadKind::Require, &[]);
    require_paths.sort();
    let mut expected_require = vec![
        (populated.join("src/local-cjs"), Directory, None),
        (populated.join("src/ui"), Directory, Some(populated.clone())),
        (legacy.join("src"), Directory, Some(legacy)),
        (kit.join("src/public-cjs"), Directory, Some(kit.clone())),
        (kit.join("src/index.ts"), Exact, Some(kit.clone())),
        (kit.join("src/index.ts"), Exact, Some(kit)),
    ];
    expected_require.sort();
    assert_eq!(require_paths, expected_require);

    let (clean, clean_workspace) = load_clean_workspace();
    assert!(clean_workspace
        .named_prefix_paths(
            "#widgets/",
            &clean.join("src/app.ts"),
            WorkspaceLoadKind::Import,
            &[],
        )
        .is_empty());
    assert!(clean_workspace
        .named_prefix_paths(
            "#widgets/",
            &clean.join("packages/plain/src/index.ts"),
            WorkspaceLoadKind::Import,
            &[],
        )
        .is_empty());
}

#[test]
fn vitest_projection_skips_ordinary_workspace_targets() {
    let package = load_package(&fixture_dir("ordinary"));
    let map = IndexedWorkspaceMap::from_packages(vec![package]);
    assert!(map.vitest_resolver(&[], false, false).is_none());
    assert!(map.vitest_resolver(&[], true, false).is_some());
    assert!(map.vitest_resolver(&[], false, false).is_none());
}

#[test]
fn runner_projection_keys_keep_vitest_modes_out_of_jest_conditions() {
    let dir = fixture_dir("runner-profiles");
    let map = IndexedWorkspaceMap::from_packages(vec![load_package(&dir)]);
    let vitest = map.vitest_resolver(&[], true, false).unwrap();
    let jest = map.jest_resolver(&["browser".into()], false).unwrap();
    let source = dir.join("consumer.test.js");

    assert_ne!(vitest.condition_key(), jest.condition_key());
    assert_eq!(
        vitest.targets(&source, "runner-profiles/tools", false, |_| true),
        [dir.join("dev.js"), dir.join("prod.js")]
    );
    assert_eq!(
        jest.targets(&source, "runner-profiles/tools", false, |_| true),
        [dir.join("browser.js")]
    );
}

#[test]
fn vitest_projection_leaves_an_ordinary_exact_match_to_the_graph() {
    let dir = fixture_dir("mixed");
    let map = IndexedWorkspaceMap::from_packages(vec![load_package(&dir)]);
    let resolver = map
        .vitest_resolver(&["worker".into()], false, false)
        .unwrap();
    let source = dir.join("consumer.test.js");
    assert_eq!(
        resolver.targets(&source, "mixed/parser", false, |_| true),
        [dir.join("parser.js")]
    );
    assert_eq!(
        resolver.targets(&source, "mixed/parser", true, |_| true),
        [dir.join("parser.cjs")]
    );
    assert!(resolver
        .targets(&source, "mixed/dual", false, |_| true)
        .is_empty());
}

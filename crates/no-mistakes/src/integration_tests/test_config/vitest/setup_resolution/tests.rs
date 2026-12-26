use super::*;
use crate::codebase::ts_resolver::ImportClassification;

struct MissingSourceResolver;

#[test]
fn commonjs_setup_dynamic_import_and_package_entry_follow_import_conditions() {
    use crate::codebase::ts_resolver::{
        ScopedImportResolver, TsConfigCatalog, WorkspaceFallbackResolver,
    };

    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/workspace-node-module-mode/fixture"),
    );
    let files = crate::codebase::ts_source::discover_visible_paths(&root);
    let workspace = crate::codebase::workspaces::load_indexed_from_files(&root, &files).unwrap();
    let catalog = TsConfigCatalog::from_visible(&root, std::slice::from_ref(&root), &files);
    let visible = files.into_iter().collect::<crate::fx::PathSet>();
    let scoped = ScopedImportResolver::from_visible(&catalog, &visible);
    let resolver = WorkspaceFallbackResolver::new(&scoped, &workspace, &visible);
    let setup = root.join("setup.cts");
    let require = root.join("common.cjs");
    assert_eq!(resolver.resolve("reef", &setup).as_ref(), Some(&require));

    let mut candidates = BTreeSet::new();
    runtime_setup_candidates(&setup, &root, &resolver, &mut candidates);
    let source = root.join(".no-mistakes-vitest-setup.ts");
    let (target, entries) = resolve_setup_specifier("reef", &source, &resolver);
    let branches = |paths: &BTreeSet<PathBuf>| {
        ["esm.mjs", "common.cjs"]
            .into_iter()
            .filter(|file| paths.contains(&root.join(file)))
            .collect::<Vec<_>>()
    };
    let entry = target.as_deref().and_then(Path::file_name).unwrap();
    assert_eq!(
        (branches(&candidates), entry, branches(&entries)),
        (
            vec!["esm.mjs"],
            std::ffi::OsStr::new("esm.mjs"),
            vec!["esm.mjs"]
        ),
        "dynamic setup candidates, package setup target, package setup candidates"
    );
}

impl ImportResolution for MissingSourceResolver {
    fn matches_paths_alias(&self, _: &str, _: &Path) -> bool {
        false
    }

    fn resolve(&self, _: &str, _: &Path) -> Option<PathBuf> {
        unreachable!("a missing setup source has no imports to resolve")
    }

    fn resolution_candidates(&self, _: &str, _: &Path) -> BTreeSet<PathBuf> {
        unreachable!("a missing setup source has no imports to resolve")
    }

    fn visible_files(&self) -> Option<&dyn crate::codebase::ts_resolver::VisiblePathLookup> {
        None
    }

    fn classify_import(
        &self,
        _: &str,
        _: &Path,
        _: &crate::codebase::workspaces::IndexedWorkspaceMap,
        _: &dyn crate::codebase::ts_resolver::VisiblePathLookup,
        _: crate::codebase::dependencies::extract::ImportKind,
    ) -> ImportClassification {
        unreachable!("a missing setup source has no imports to classify")
    }
}

#[test]
fn deleted_runtime_setup_source_skips_transitive_import_walk() {
    // This fixture deliberately leaves only runtime.d.ts after runtime.ts is
    // deleted. The missing source must not abort runner-config parsing.
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/vitest-declaration-runtime-deleted");
    let mut candidates = BTreeSet::new();

    runtime_setup_candidates(
        &root.join("setup/runtime.ts"),
        &root,
        &MissingSourceResolver,
        &mut candidates,
    );

    assert!(candidates.is_empty());
}

fn json_import_fixture_root() -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/check/integration-setup-json-import"),
    )
}

#[test]
fn json_setup_import_is_never_parsed() {
    // Pin the invariant fix 2 protects: a resolved JSON specifier (e.g.
    // `with { type: 'json' }`) short-circuits before `read_request_source`/
    // `with_program`, so it never reaches the resolver-call branches guarded
    // by this test's `MissingSourceResolver` (its methods are `unreachable!`).
    // `.json` also fails to parse on its own (`unsupported JavaScript/
    // TypeScript file`), so this alone would not panic without fix 2 either;
    // fix 2's real payoff is skipping a wasted read/parse and a poisoned
    // request-scoped `ParsedProgramCache` entry (see `cache.rs` fix 1, which
    // is the fix that a regression here would actually be masking).
    let root = json_import_fixture_root();
    let mut candidates = BTreeSet::new();

    runtime_setup_candidates(
        &root.join("localization/catalog/aliases.json"),
        &root,
        &MissingSourceResolver,
        &mut candidates,
    );

    assert!(candidates.is_empty());
}

#[test]
fn json_setup_import_stays_a_trigger_candidate_through_a_real_resolver() {
    // Walking the real setup file must still record the JSON catalog as a
    // deletion-trigger candidate (recall is preserved) even though fix 2
    // never parses it. `resolution_candidates` records the candidate before
    // `collect_runtime_setup_candidates` ever inspects the extension.
    let root = json_import_fixture_root();
    let tsconfig = crate::integration_tests::test_support::tsconfig_without_config(&root);
    let resolver = crate::codebase::ts_resolver::ImportResolver::new(&tsconfig);
    let mut candidates = BTreeSet::new();

    runtime_setup_candidates(
        &root.join("setup/vitest.setup.mts"),
        &root,
        &resolver,
        &mut candidates,
    );

    assert!(
        candidates.contains(&root.join("localization/catalog/aliases.json")),
        "{candidates:#?}"
    );
}

#[test]
fn vitest_literal_setup_resolution_preserves_aliases_absolute_paths_and_missing_candidates() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/vitest-literal-setups"),
    );
    let mut tsconfig = crate::integration_tests::test_support::tsconfig_without_config(&root);
    tsconfig.paths = vec![("@setup/*".into(), vec!["aliases/*".into()])];
    let resolver = crate::codebase::ts_resolver::ImportResolver::new(&tsconfig);
    let source = root.join("web/.no-mistakes-vitest-setup.ts");
    for (specifier, expected) in [
        ("setup/start.ts".to_string(), "web/setup/start.ts"),
        ("./setup/start.ts".to_string(), "web/setup/start.ts"),
        ("../node/setup/start.ts".to_string(), "node/setup/start.ts"),
        (
            root.join("web/setup/start.ts")
                .to_string_lossy()
                .into_owned(),
            "web/setup/start.ts",
        ),
        ("@setup/start.ts".to_string(), "aliases/start.ts"),
    ] {
        let (target_path, candidates) = resolve_setup_specifier(&specifier, &source, &resolver);
        assert_eq!(target_path, Some(root.join(expected)), "{specifier}");
        assert!(
            candidates.contains(&root.join(expected)),
            "{specifier}: {candidates:?}"
        );
    }
    let (target_path, candidates) = resolve_setup_specifier("setup/deleted.ts", &source, &resolver);
    assert!(target_path.is_none());
    assert!(candidates.contains(&root.join("web/setup/deleted.ts")));
}

use super::super::{AmbientCheck, AmbientModulesCache};
use super::edges_fixture;
use no_mistakes_invocation::RepoPath;
use std::path::PathBuf;

fn check_in_cfg(cfg_name: &str, specifier: &str) -> AmbientCheck {
    let root = edges_fixture();
    let target = crate::codebase::queries::shared::resolve_target(
        &PathBuf::from("src/valid.ts"),
        Some(&root),
        None,
    )
    .unwrap();
    let workspace = target.session.workspace(&root);
    let cache = AmbientModulesCache::default();
    let cfg = RepoPath::resolve_os_path(&root, cfg_name);
    cache.check(
        specifier,
        &target.abs_file,
        &root,
        Some(&cfg),
        &target.sources,
        &workspace,
    )
}

#[test]
fn subpath_type_entries_siblings_and_scoped_packages_resolve() {
    let root = edges_fixture();
    let target = crate::codebase::queries::shared::resolve_target(
        &PathBuf::from("src/valid.ts"),
        Some(&root),
        None,
    )
    .unwrap();
    let workspace = target.session.workspace(&root);
    let cache = AmbientModulesCache::default();
    let cfg = RepoPath::resolve_os_path(&root, "tsconfig.json");
    for declared in [
        "canvas-kit/sub-file",
        "canvas-kit/sub-dir-index",
        "canvas-kit/sub-nested-pkg",
        "canvas-kit/from-js-sibling",
        "canvas-kit/from-mjs-sibling",
        "canvas-kit/from-cjs-sibling",
        "canvas-kit/from-fallback-index",
        "canvas-kit/from-scoped-at-types",
        "canvas-kit/from-scoped-sub",
    ] {
        assert!(
            matches!(
                cache.check(
                    declared,
                    &target.abs_file,
                    &root,
                    Some(&cfg),
                    &target.sources,
                    &workspace,
                ),
                AmbientCheck::Declared
            ),
            "expected Declared for {declared}"
        );
    }
    assert!(
        matches!(
            cache.check(
                "canvas-kit/missing",
                &target.abs_file,
                &root,
                Some(&cfg),
                &target.sources,
                &workspace,
            ),
            AmbientCheck::NotDeclared
        ),
        "missing subpath ref must not hide unresolved import or warn"
    );
}

#[test]
fn invalid_manifests_exports_and_types_versions_only_warn() {
    for (cfg, expected_file) in [
        (
            "tsconfig.bad-manifest.json",
            "bad-manifest-pkg/package.json",
        ),
        (
            "tsconfig.array-exports.json",
            "array-exports-pkg/package.json",
        ),
        (
            "tsconfig.types-versions-only.json",
            "types-versions-only/package.json",
        ),
        (
            "tsconfig.bad-nested-manifest.json",
            "subpath-pkg/bad-nested/package.json",
        ),
    ] {
        match check_in_cfg(cfg, "canvas-kit/missing") {
            AmbientCheck::Incomplete(warnings) => {
                assert_eq!(warnings.len(), 1, "{cfg}: {warnings:?}");
                assert!(
                    warnings[0].file.ends_with(expected_file),
                    "{cfg}: {:?}",
                    warnings[0].file
                );
            }
            _ => panic!("expected Incomplete warning for {cfg}"),
        }
    }
}

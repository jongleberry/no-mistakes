use super::super::{AmbientCheck, AmbientModulesCache};
use super::edges_fixture;
use no_mistakes_invocation::RepoPath;
use std::path::PathBuf;

fn check_cfg(cfg_name: &str, specifier: &str) -> AmbientCheck {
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
fn reference_comments_extensionless_paths_and_relative_types() {
    assert!(matches!(
        check_cfg("tsconfig.json", "canvas-kit/from-no-ext-ref"),
        AmbientCheck::Declared
    ));
    assert!(matches!(
        check_cfg(
            "tsconfig.relative-types.json",
            "canvas-kit/from-relative-types"
        ),
        AmbientCheck::Declared
    ));
    assert!(matches!(
        check_cfg(
            "tsconfig.type-roots-explicit-miss.json",
            "canvas-kit/from-js-sibling"
        ),
        AmbientCheck::NotDeclared
    ));
}

#[test]
fn type_roots_skip_missing_files_hidden_and_shadowed_entries() {
    let root = edges_fixture();
    let target = crate::codebase::queries::shared::resolve_target(
        &PathBuf::from("src/valid.ts"),
        Some(&root),
        None,
    )
    .unwrap();
    let workspace = target.session.workspace(&root);
    let cache = AmbientModulesCache::default();
    let cfg = RepoPath::resolve_os_path(&root, "tsconfig.type-roots-edges.json");
    assert!(matches!(
        cache.check(
            "canvas-kit/from-primary-root",
            &target.abs_file,
            &root,
            Some(&cfg),
            &target.sources,
            &workspace,
        ),
        AmbientCheck::Declared
    ));
    for missing in [
        "canvas-kit/from-shadowed-root",
        "canvas-kit/from-hidden",
        "canvas-kit/missing",
    ] {
        assert!(
            matches!(
                cache.check(
                    missing,
                    &target.abs_file,
                    &root,
                    Some(&cfg),
                    &target.sources,
                    &workspace,
                ),
                AmbientCheck::NotDeclared
            ),
            "expected NotDeclared for {missing}"
        );
    }
}

#[test]
fn out_dir_and_root_dir_filter_ambient_declarations() {
    assert!(matches!(
        check_cfg("tsconfig.out-dir.json", "canvas-kit/from-out-src"),
        AmbientCheck::Declared
    ));
    assert!(matches!(
        check_cfg("tsconfig.out-dir.json", "canvas-kit/from-out-dir"),
        AmbientCheck::NotDeclared
    ));
}

#[test]
fn non_directory_parents_report_incomplete_warnings() {
    for (cfg, expected_file) in [
        ("tsconfig.type-roots-enotdir.json", "src/valid.ts/child"),
        ("tsconfig.walk-enotdir.json", "src/valid.ts/nested"),
    ] {
        match check_cfg(cfg, "canvas-kit/missing") {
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

#[test]
fn custom_type_roots_reference_types_falls_back_to_at_types() {
    for declared in ["canvas-kit/from-ref-at-types", "canvas-kit/from-dual-ref"] {
        assert!(
            matches!(
                check_cfg("tsconfig.custom-roots-ref-fallback.json", declared),
                AmbientCheck::Declared
            ),
            "expected Declared for {declared}"
        );
    }
}

#[test]
fn forced_modules_ignore_declare_module_outside_declarations() {
    for ignored in [
        "canvas-kit/from-mts",
        "canvas-kit/from-cts",
        "canvas-kit/from-force-ts",
    ] {
        assert!(
            matches!(
                check_cfg("tsconfig.forced-modules.json", ignored),
                AmbientCheck::NotDeclared
            ),
            "expected NotDeclared for {ignored}"
        );
    }
    for declared in ["canvas-kit/from-dmts", "canvas-kit/from-force-dts"] {
        assert!(
            matches!(
                check_cfg("tsconfig.forced-modules.json", declared),
                AmbientCheck::Declared
            ),
            "expected Declared for {declared}"
        );
    }
}

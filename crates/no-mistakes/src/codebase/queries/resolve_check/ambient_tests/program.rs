use super::super::{AmbientCheck, AmbientModulesCache};
use super::program_fixture;
use no_mistakes_invocation::RepoPath;
use std::path::PathBuf;

#[test]
fn ambient_program_forms_and_exclude_rules_match_typescript() {
    let root = program_fixture();
    let target = crate::codebase::queries::shared::resolve_target(
        &PathBuf::from("src/index.ts"),
        Some(&root),
        None,
    )
    .unwrap();
    let workspace = target.session.workspace(&root);
    let cache = AmbientModulesCache::default();
    let cfg = RepoPath::resolve_os_path(&root, "tsconfig.json");
    for declared in [
        "canvas-kit/from-script",
        "canvas-kit/from-ref-path",
        "canvas-kit/from-ref-types",
        "canvas-kit/from-ref-types-sub",
        "canvas-kit/from-auto-types",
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
            "{declared}"
        );
    }
    for missing in ["canvas-kit/from-augment", "canvas-kit/missing"] {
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
            "{missing}"
        );
    }

    let check_cfg = |cfg_name: &str, file: &str, spec: &str| {
        cache.check(
            spec,
            &RepoPath::resolve_os_path(&root, file),
            &root,
            Some(&RepoPath::resolve_os_path(&root, cfg_name)),
            &target.sources,
            &workspace,
        )
    };
    assert!(matches!(
        check_cfg(
            "tsconfig.explicit-types.json",
            "src/types-check.ts",
            "canvas-kit/from-explicit-types"
        ),
        AmbientCheck::Declared
    ));
    assert!(matches!(
        check_cfg(
            "tsconfig.explicit-types.json",
            "src/types-check.ts",
            "canvas-kit/from-auto-types"
        ),
        AmbientCheck::NotDeclared
    ));
    assert!(matches!(
        check_cfg(
            "tsconfig.no-types.json",
            "src/types-check.ts",
            "canvas-kit/from-auto-types"
        ),
        AmbientCheck::NotDeclared
    ));
    assert!(matches!(
        check_cfg(
            "tsconfig.type-roots.json",
            "src/types-check.ts",
            "canvas-kit/from-type-root"
        ),
        AmbientCheck::Declared
    ));
    assert!(matches!(
        check_cfg(
            "tsconfig.include-exclude.json",
            "src/exclude-check.ts",
            "canvas-kit/from-excluded"
        ),
        AmbientCheck::NotDeclared
    ));
    assert!(matches!(
        check_cfg(
            "tsconfig.files-bypass-exclude.json",
            "src/exclude-check.ts",
            "canvas-kit/from-excluded"
        ),
        AmbientCheck::Declared
    ));
    assert!(matches!(
        check_cfg(
            "solution/tsconfig.json",
            "solution/app/entry.ts",
            "canvas-kit/from-app-ref"
        ),
        AmbientCheck::Declared
    ));
    assert!(matches!(
        check_cfg(
            "solution/tsconfig.json",
            "solution/app/entry.ts",
            "canvas-kit/from-worker-ref"
        ),
        AmbientCheck::NotDeclared
    ));
    match check_cfg(
        "solution-broken/tsconfig.json",
        "solution/app/entry.ts",
        "canvas-kit/missing",
    ) {
        AmbientCheck::Incomplete(warnings) => {
            assert_eq!(warnings.len(), 1);
            assert!(warnings[0]
                .file
                .to_string_lossy()
                .ends_with("solution-broken/tsconfig.missing.json"));
        }
        _ => panic!("expected warning for broken solution reference"),
    }
}

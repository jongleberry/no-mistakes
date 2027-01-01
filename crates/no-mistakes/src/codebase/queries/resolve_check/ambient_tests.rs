use super::{AmbientCheck, AmbientModulesCache};
use crate::codebase::queries::resolve_check::{
    batch_report_from_prepared_facts, PreparedResolveCheckResolution,
};
use crate::codebase::ts_source::{SourceAccess, SourceReadOutcome};
use crate::codebase::workspace_resolution::IndexedWorkspaceMap;
use no_mistakes_ts_analysis::source_access::JsonParseOutcome;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Barrier};

fn ambient_fixture() -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/resolve-check-ambient-subpaths/fixture"),
    )
}

fn program_fixture() -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/resolve-check-ambient-program/fixture"),
    )
}

struct DeniedDeclarations<S> {
    inner: S,
}

impl<S: SourceAccess> SourceAccess for DeniedDeclarations<S> {
    fn read_path(&self, path: &Path) -> SourceReadOutcome {
        self.inner.read_path(path)
    }

    fn read_source_path(&self, path: &Path) -> SourceReadOutcome {
        if path.extension().and_then(|ext| ext.to_str()) == Some("ts")
            && path.to_string_lossy().ends_with(".d.ts")
        {
            return Err(Arc::new(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "blocked for test",
            )));
        }
        self.inner.read_source_path(path)
    }

    fn parse_json_path(&self, path: &Path) -> JsonParseOutcome {
        self.inner.parse_json_path(path)
    }
}

#[test]
fn unreadable_declaration_file_warns_and_does_not_report_subpath() {
    let root = ambient_fixture();
    let target = crate::codebase::queries::shared::resolve_target(
        &PathBuf::from("app/index.ts"),
        Some(&root),
        None,
    )
    .unwrap();
    let cache = AmbientModulesCache::default();
    let workspace = target.session.workspace(&root);
    let denied = DeniedDeclarations {
        inner: Arc::clone(&target.sources),
    };
    let result = cache.check(
        "canvas-kit/missing",
        &target.abs_file,
        &root,
        Some(&root.join("tsconfig.json")),
        &denied,
        &workspace,
    );
    match result {
        AmbientCheck::Incomplete(warnings) => {
            assert!(!warnings.is_empty());
            assert!(warnings
                .iter()
                .all(|w| w.file.to_string_lossy().ends_with(".d.ts")));
        }
        _ => panic!("expected incomplete ambient result with warnings"),
    }
}

#[test]
fn files_only_and_missing_base_configs_match_typescript_scope() {
    let root = ambient_fixture();
    let target = crate::codebase::queries::shared::resolve_target(
        &PathBuf::from("app/index.ts"),
        Some(&root),
        None,
    )
    .unwrap();
    let workspace: Arc<IndexedWorkspaceMap> = target.session.workspace(&root);

    let files_only = AmbientModulesCache::default();
    let files_only_cfg = root.join("tsconfig.files-only.json");
    assert!(matches!(
        files_only.check(
            "canvas-kit/root-params",
            &target.abs_file,
            &root,
            Some(&files_only_cfg),
            &target.sources,
            &workspace,
        ),
        AmbientCheck::Declared
    ));
    assert!(matches!(
        files_only.check(
            "canvas-kit/doc.gql",
            &target.abs_file,
            &root,
            Some(&files_only_cfg),
            &target.sources,
            &workspace,
        ),
        AmbientCheck::NotDeclared
    ));

    let missing_base = AmbientModulesCache::default();
    let missing_base_cfg = root.join("tsconfig.missing-base.json");
    match missing_base.check(
        "canvas-kit/missing",
        &target.abs_file,
        &root,
        Some(&missing_base_cfg),
        &target.sources,
        &workspace,
    ) {
        AmbientCheck::Incomplete(warnings) => {
            assert_eq!(warnings.len(), 1);
            assert!(warnings[0]
                .file
                .to_string_lossy()
                .ends_with("tsconfig.missing-base.json"));
        }
        _ => panic!("expected incomplete result naming missing base config"),
    }
    assert!(matches!(
        missing_base.check(
            "canvas-kit/missing",
            &target.abs_file,
            &root,
            None,
            &target.sources,
            &workspace,
        ),
        AmbientCheck::NotDeclared
    ));
    assert!(matches!(
        files_only.check(
            "canvas-kit/from-equals",
            &target.abs_file,
            &root,
            Some(&root.join("tsconfig.json")),
            &target.sources,
            &workspace,
        ),
        AmbientCheck::NotDeclared
    ));
}

#[test]
fn ordinary_run_does_not_read_declaration_files() {
    let root = ambient_fixture();
    let target = crate::codebase::queries::shared::resolve_target(
        &PathBuf::from("app/valid.ts"),
        Some(&root),
        None,
    )
    .unwrap();
    let facts = crate::codebase::queries::reverse::collect_target_import_facts(
        &target,
        std::slice::from_ref(&target),
    );
    let workspace = target.session.workspace(&root);
    let report = batch_report_from_prepared_facts(
        &root,
        vec![target.abs_file.clone()],
        &facts,
        PreparedResolveCheckResolution {
            visible: target.visible_files(),
            source_store: &target.sources,
            explicit_tsconfig: None,
            session: &target.session,
            workspace: &workspace,
        },
    )
    .unwrap();
    assert_eq!(serde_json::to_value(&report).unwrap()["allResolve"], true);
    let cache = AmbientModulesCache::default();
    let before_ambient = target.sources.physical_read_count();
    assert!(matches!(
        cache.check(
            "canvas-kit/root-params",
            &target.abs_file,
            &root,
            Some(&root.join("tsconfig.json")),
            &target.sources,
            &workspace,
        ),
        AmbientCheck::Declared
    ));
    assert_eq!(
        target.sources.physical_read_count() - before_ambient,
        6,
        "all 4 ambient .d.ts files, missing-env.d.ts, and app/index.ts must be unread until ambient scan runs"
    );
}

#[test]
fn concurrent_lookup_loads_each_tsconfig_scope_once() {
    let root = program_fixture();
    let target = crate::codebase::queries::shared::resolve_target(
        &PathBuf::from("src/index.ts"),
        Some(&root),
        None,
    )
    .unwrap();
    let workspace = target.session.workspace(&root);
    let cache = Arc::new(AmbientModulesCache::default());
    let tsconfig = root.join("tsconfig.json");
    let barrier = Arc::new(Barrier::new(4));
    std::thread::scope(|scope| {
        for _ in 0..4 {
            let cache = Arc::clone(&cache);
            let barrier = Arc::clone(&barrier);
            let sources = Arc::clone(&target.sources);
            let workspace = Arc::clone(&workspace);
            let root = &root;
            let file = &target.abs_file;
            let tsconfig = &tsconfig;
            scope.spawn(move || {
                barrier.wait();
                assert!(matches!(
                    cache.check(
                        "canvas-kit/from-script",
                        file,
                        root,
                        Some(tsconfig),
                        &sources,
                        &workspace,
                    ),
                    AmbientCheck::Declared
                ));
            });
        }
    });
    assert_eq!(cache.load_count(), 1);
}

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
    let cfg = root.join("tsconfig.json");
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
            &root.join(file),
            &root,
            Some(&root.join(cfg_name)),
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

use super::{AmbientCheck, AmbientModulesCache};
use crate::codebase::ts_source::{SourceAccess, SourceReadOutcome};
use crate::codebase::workspace_resolution::IndexedWorkspaceMap;
use no_mistakes_ts_analysis::source_access::JsonParseOutcome;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[path = "ambient_tests/concurrency.rs"]
mod concurrency;
#[path = "ambient_tests/edges.rs"]
mod edges;
#[path = "ambient_tests/packages.rs"]
mod packages;
#[path = "ambient_tests/program.rs"]
mod program;

pub(super) fn ambient_fixture() -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/resolve-check-ambient-subpaths/fixture"),
    )
}

pub(super) fn edges_fixture() -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/resolve-check-ambient-edges/fixture"),
    )
}

pub(super) fn program_fixture() -> PathBuf {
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
fn inaccessible_walk_still_marks_ambient_scope_incomplete() {
    let root = ambient_fixture();
    let mut warnings = Vec::new();
    super::push_walk_warning(
        &mut warnings,
        &root,
        &root.join("src"),
        ignore::Error::Io(io::ErrorKind::PermissionDenied.into()),
    );
    let report = super::to_report_warnings(warnings, &root);
    assert_eq!(report.len(), 1);
    assert_eq!(report[0].file, "src");
    assert_eq!(report[0].kind, "ambient-declaration-incomplete");
}

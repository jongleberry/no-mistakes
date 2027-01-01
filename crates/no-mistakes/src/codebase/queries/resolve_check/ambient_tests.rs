use super::AmbientModulesCache;
use crate::codebase::queries::resolve_check::{
    batch_report_from_prepared_facts, PreparedResolveCheckResolution,
};
use crate::codebase::ts_source::{SourceAccess, SourceReadOutcome};
use crate::codebase::workspace_resolution::IndexedWorkspaceMap;
use no_mistakes_ts_analysis::source_access::JsonParseOutcome;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn ambient_fixture() -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/resolve-check-ambient-subpaths/fixture"),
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
fn unreadable_declaration_file_does_not_report_subpath() {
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
    assert!(cache.declares(
        "canvas-kit/missing",
        &root,
        Some(&root.join("tsconfig.json")),
        &denied,
        &workspace,
    ));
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
    assert!(files_only.declares(
        "canvas-kit/root-params",
        &root,
        Some(&files_only_cfg),
        &target.sources,
        &workspace,
    ));
    assert!(!files_only.declares(
        "canvas-kit/doc.gql",
        &root,
        Some(&files_only_cfg),
        &target.sources,
        &workspace,
    ));

    let missing_base = AmbientModulesCache::default();
    let missing_base_cfg = root.join("tsconfig.missing-base.json");
    assert!(missing_base.declares(
        "canvas-kit/missing",
        &root,
        Some(&missing_base_cfg),
        &target.sources,
        &workspace,
    ));
    assert!(!missing_base.declares(
        "canvas-kit/missing",
        &root,
        None,
        &target.sources,
        &workspace,
    ));
    assert!(!files_only.declares(
        "canvas-kit/from-equals",
        &root,
        Some(&root.join("tsconfig.json")),
        &target.sources,
        &workspace,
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
    assert!(cache.declares(
        "canvas-kit/root-params",
        &root,
        Some(&root.join("tsconfig.json")),
        &target.sources,
        &workspace,
    ));
    assert_eq!(
        target.sources.physical_read_count() - before_ambient,
        5,
        "all 4 ambient .d.ts files and missing-env.d.ts must be unread until ambient scan runs"
    );
}

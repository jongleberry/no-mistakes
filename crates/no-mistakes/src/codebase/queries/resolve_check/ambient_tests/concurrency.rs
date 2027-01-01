use super::super::{AmbientCheck, AmbientModulesCache};
use super::{ambient_fixture, program_fixture};
use crate::codebase::queries::resolve_check::{
    batch_report_from_prepared_facts, PreparedResolveCheckResolution,
};
use crate::codebase::ts_source::{SourceAccess, SourceReadOutcome};
use no_mistakes_invocation::RepoPath;
use no_mistakes_ts_analysis::source_access::JsonParseOutcome;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Barrier};

struct CountingSources<S> {
    inner: S,
    tsconfig_reads: AtomicUsize,
    ambient_script_reads: AtomicUsize,
}

impl<S> CountingSources<S> {
    fn new(inner: S) -> Self {
        Self {
            inner,
            tsconfig_reads: AtomicUsize::new(0),
            ambient_script_reads: AtomicUsize::new(0),
        }
    }

    fn tsconfig_reads(&self) -> usize {
        self.tsconfig_reads.load(Ordering::SeqCst)
    }

    fn ambient_script_reads(&self) -> usize {
        self.ambient_script_reads.load(Ordering::SeqCst)
    }
}

impl<S: SourceAccess> SourceAccess for CountingSources<S> {
    fn read_path(&self, path: &Path) -> SourceReadOutcome {
        if path.ends_with("tsconfig.json") {
            self.tsconfig_reads.fetch_add(1, Ordering::SeqCst);
        }
        self.inner.read_path(path)
    }

    fn read_source_path(&self, path: &Path) -> SourceReadOutcome {
        if path.ends_with("src/ambient-script.ts") {
            self.ambient_script_reads.fetch_add(1, Ordering::SeqCst);
        }
        self.inner.read_source_path(path)
    }

    fn parse_json_path(&self, path: &Path) -> JsonParseOutcome {
        if path.ends_with("tsconfig.json") {
            self.tsconfig_reads.fetch_add(1, Ordering::SeqCst);
        }
        self.inner.parse_json_path(path)
    }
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
    let counting = Arc::new(CountingSources::new(Arc::clone(&target.sources)));
    let cache = Arc::new(AmbientModulesCache::default());
    let tsconfig = RepoPath::resolve_os_path(&root, "tsconfig.json");
    let barrier = Arc::new(Barrier::new(4));
    std::thread::scope(|scope| {
        for _ in 0..4 {
            let cache = Arc::clone(&cache);
            let barrier = Arc::clone(&barrier);
            let counting = Arc::clone(&counting);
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
                        counting.as_ref(),
                        &workspace,
                    ),
                    AmbientCheck::Declared
                ));
            });
        }
    });
    assert_eq!(counting.tsconfig_reads(), 1);
    assert_eq!(counting.ambient_script_reads(), 1);
}

#[test]
fn shared_ambient_files_are_parsed_once_across_tsconfigs() {
    let root = ambient_fixture();
    let target = crate::codebase::queries::shared::resolve_target(
        &PathBuf::from("app/index.ts"),
        Some(&root),
        None,
    )
    .unwrap();
    let workspace = target.session.workspace(&root);
    let cache = AmbientModulesCache::default();
    let files_only = RepoPath::resolve_os_path(&root, "tsconfig.files-only.json");
    let full = RepoPath::resolve_os_path(&root, "tsconfig.json");
    assert!(matches!(
        cache.check(
            "canvas-kit/root-params",
            &target.abs_file,
            &root,
            Some(&files_only),
            &target.sources,
            &workspace,
        ),
        AmbientCheck::Declared
    ));
    let after_first = cache.file_cache.parse_count();
    assert_eq!(after_first, 1);
    assert!(matches!(
        cache.check(
            "canvas-kit/doc.gql",
            &target.abs_file,
            &root,
            Some(&full),
            &target.sources,
            &workspace,
        ),
        AmbientCheck::Declared
    ));
    // Full config adds 3 declaration files in `types/` while reusing root-params.d.ts.
    assert_eq!(cache.file_cache.parse_count() - after_first, 3);
}

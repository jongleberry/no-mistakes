// no-mistakes-disable-file test-correspondence: covers components/expand.rs no-component fast path
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

#[derive(Default)]
struct CountingResolver {
    calls: AtomicUsize,
    overlap: Option<(Mutex<BTreeSet<PathBuf>>, Condvar)>,
}

impl CountingResolver {
    fn started(&self, from: &Path) {
        self.calls.fetch_add(1, Ordering::Relaxed);
        if let Some((paths, ready)) = &self.overlap {
            let mut started = paths.lock().unwrap();
            started.insert(from.to_owned());
            ready.notify_all();
            let (started, _) = ready
                .wait_timeout_while(started, Duration::from_secs(5), |seen| seen.len() < 2)
                .unwrap();
            let count = started.len();
            drop(started);
            assert_eq!(
                count, 2,
                "seed resolution timed out waiting for a second importer"
            );
        }
    }
}

impl crate::codebase::ts_resolver::ImportResolution for CountingResolver {
    fn resolve(&self, _specifier: &str, from: &Path) -> Option<PathBuf> {
        self.started(from);
        None
    }
    fn resolution_candidates(&self, _specifier: &str, _from: &Path) -> BTreeSet<PathBuf> {
        BTreeSet::new()
    }
    fn visible_files(&self) -> Option<&dyn crate::codebase::ts_resolver::VisiblePathLookup> {
        None
    }
    fn classify_import(
        &self,
        _specifier: &str,
        from: &Path,
        _workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
        _visible: &dyn crate::codebase::ts_resolver::VisiblePathLookup,
        _kind: crate::codebase::dependencies::extract::ImportKind,
    ) -> crate::codebase::ts_resolver::ImportClassification {
        self.started(from);
        crate::codebase::ts_resolver::ImportClassification::unresolved()
    }
    fn matches_paths_alias(&self, specifier: &str, _from: &Path) -> bool {
        specifier.starts_with("@/")
    }
}

struct EmptyVisible;

impl crate::codebase::ts_resolver::VisiblePathLookup for EmptyVisible {
    fn contains_visible(&self, _path: &Path) -> bool {
        false
    }
    fn visible_len(&self) -> usize {
        0
    }
    fn visible_cache_key(&self) -> Vec<PathBuf> {
        Vec::new()
    }
}

#[test]
fn expand_skips_non_workspace_specifiers_when_repo_has_no_components() {
    use super::super::components::{expand_missing_with_resolver, ExpandMissingRequest};
    use crate::codebase::dependencies::extract::{ExtractedImport, ImportKind};
    use crate::codebase::ts_source::facts::{TsFactContext, TsFactMap, TsFactPlan, TsFileFacts};
    use crate::codebase::workspace_resolution::{IndexedWorkspaceMap, WorkspacePackage};

    let app_file = PathBuf::from("/repo/packages/app/src/index.ts");
    let pkg_dir = PathBuf::from("/repo/packages/ui");
    let workspace = IndexedWorkspaceMap::from_packages(vec![WorkspacePackage {
        name: "@repo/ui".into(),
        dir: pkg_dir,
        entry: None,
        exports: None,
        imports: None,
    }]);

    let make_import = |spec: &str, line: u32| ExtractedImport {
        specifier: spec.into(),
        kind: ImportKind::Static,
        line,
        function_scope: None,
        function_scope_id: None,
        side_effect_only: false,
        re_export: false,
        runtime_reachable: false,
        mixed_type_and_value: false,
        computed: false,
    };
    let mut file_facts = TsFileFacts::default();
    file_facts.imports.push(make_import("./local", 1));
    file_facts.imports.push(make_import("@/alias", 2));
    file_facts.imports.push(make_import("@repo/ui/Card.vue", 3));
    let facts =
        TsFactMap::from_iter_with_plan([(app_file.clone(), file_facts)], TsFactPlan::imports());
    let inv = Arc::new(crate::codebase::ts_source::FileInventory::from_paths(
        std::slice::from_ref(&app_file),
    ));
    let sources = crate::codebase::ts_source::SourceStore::new(inv);
    let session = crate::codebase::analysis_session::AnalysisSession::disabled();
    let resolver = CountingResolver::default();
    let expansion = expand_missing_with_resolver(ExpandMissingRequest {
        seed_paths: std::slice::from_ref(&app_file),
        lookup: &facts,
        resolver: &resolver,
        workspace: &workspace,
        visible: &EmptyVisible,
        session: &session,
        plan: TsFactPlan::imports(),
        context: &TsFactContext::default(),
        sources: &sources,
    });
    assert_eq!(
        resolver.calls.load(Ordering::Relaxed),
        1,
        "only the workspace specifier should be resolved when has_components is false"
    );
    assert_eq!(expansion.gaps.len(), 1);
    assert!(expansion.gaps[0].1.contains("@repo/ui/Card.vue"));
}

#[test]
fn component_seed_gaps_follow_first_occurrence_in_input_order() {
    assert_seed_gaps(CountingResolver::default());
}

#[test]
fn component_seed_resolutions_overlap() {
    rayon::ThreadPoolBuilder::new()
        .num_threads(2)
        .build()
        .unwrap()
        .install(|| {
            assert_seed_gaps(CountingResolver {
                overlap: Some(Default::default()),
                ..Default::default()
            });
        });
}

fn assert_seed_gaps(resolver: CountingResolver) {
    use super::super::components::{expand_missing_with_resolver, ExpandMissingRequest};
    use crate::codebase::ts_source::facts::{TsFactContext, TsFactMap, TsFactPlan};
    use crate::codebase::workspace_resolution::{IndexedWorkspaceMap, WorkspacePackage};

    let root = super::fixture(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../test-cases/component-seed-order",
    );
    let paths = [root.join("icon.ts"), root.join("badge.ts")];
    let sources = super::sources_for(&paths);
    let session = crate::codebase::analysis_session::AnalysisSession::disabled();
    let context = TsFactContext::default();
    let plan = TsFactPlan::imports();
    let facts = TsFactMap::from_iter_with_plan(
        paths.iter().map(|path| {
            let file = super::collect_file_facts_with_sources_and_session(
                &session, path, plan, &context, &sources, false,
            )
            .unwrap();
            (path.clone(), file)
        }),
        plan,
    );
    let workspace = IndexedWorkspaceMap::from_packages(vec![WorkspacePackage {
        name: "@repo/ui".into(),
        dir: root.join("ui"),
        entry: None,
        exports: None,
        imports: None,
    }]);
    let seeds = [paths[0].clone(), paths[1].clone(), paths[0].clone()];
    let expansion = expand_missing_with_resolver(ExpandMissingRequest {
        seed_paths: &seeds,
        lookup: &facts,
        resolver: &resolver,
        workspace: &workspace,
        visible: &EmptyVisible,
        session: &session,
        plan,
        context: &context,
        sources: &sources,
    });
    assert_eq!(resolver.calls.load(Ordering::Relaxed), 2);
    assert_eq!(expansion.gaps.len(), 2);
    assert_eq!(expansion.gaps[0].0, paths[0]);
    assert!(expansion.gaps[0].1.contains("@repo/ui/Icon.vue"));
    assert_eq!(expansion.gaps[1].0, paths[1]);
    assert!(expansion.gaps[1].1.contains("@repo/ui/Badge.vue"));
}

use super::{LookupHook, LOOKUP_HOOK};
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::batch::{
    collect_check_fact_batch_with_session, BatchCheckFactRequest,
};
use crate::codebase::check_facts::{
    CheckFactPlan, FamilyPathScope, PlaywrightFactPlan, PlaywrightFactSelection,
};
use crate::codebase::ts_source::facts::TsFactPlan;
use crate::codebase::ts_source::VisiblePathSnapshot;
use crate::playwright::playwright_tests::TestPolicy;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

static HOOK_TEST_LOCK: Mutex<()> = Mutex::new(());

struct HookGuard;

impl Drop for HookGuard {
    fn drop(&mut self) {
        *LOOKUP_HOOK.lock().unwrap() = None;
    }
}

fn with_lookup_hook<T>(hook: Option<LookupHook>, run: impl FnOnce() -> T) -> T {
    let _serial = HOOK_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    *LOOKUP_HOOK.lock().unwrap() = hook;
    let _guard = HookGuard;
    run()
}

fn flow_scope_fixture() -> (tempfile::TempDir, PathBuf) {
    let saved =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/playwright/flow-scope-wave");
    let fixture = crate::test_support::materialize_saved_fixture(&saved);
    let root = fixture.path().canonicalize().unwrap();
    (fixture, root)
}

fn batch_request(
    session: &AnalysisSession,
    root: &Path,
    spec: &Path,
    files: &[PathBuf],
) -> BatchCheckFactRequest {
    let snapshot = VisiblePathSnapshot::new(root);
    let sources = snapshot.source_store_for(root);
    let visible = snapshot.paths_for(root);
    let tsconfig = Arc::new(
        crate::codebase::ts_resolver::resolve_tsconfig_from_visible_and_sources(
            None, root, &visible, &sources,
        )
        .unwrap(),
    );
    let workspace = Arc::new(
        crate::codebase::workspaces::load_indexed_from_source_store(root, &sources).unwrap(),
    );
    let mut playwright = PlaywrightFactPlan::default();
    playwright.add_file(PlaywrightFactSelection {
        path: spec.to_path_buf(),
        navigation_helpers: &[],
        selector_wrappers: &[],
        selector_attributes: &["data-testid".to_string()],
        component_selector_attributes: &BTreeMap::new(),
        html_ids: false,
        test_id_attributes: &["data-testid".to_string()],
        policy: TestPolicy::default(),
        demands_text_imports: false,
    });
    playwright.include_flow_tests([spec.to_path_buf()]);
    playwright.configure_module_resolution(tsconfig, workspace, &snapshot, root);
    let _ = session;
    let mut plan = CheckFactPlan {
        playwright_test_flow: true,
        graph: TsFactPlan::imports(),
        ..Default::default()
    };
    plan.graph_context.set_visible_files(files.to_vec());
    BatchCheckFactRequest {
        root: root.to_path_buf(),
        files: files.to_vec(),
        graph_files: files.to_vec(),
        plan,
        integration_discovery: FamilyPathScope::All,
        playwright: Some(playwright),
        sources,
    }
}

#[test]
fn support_lookup_runs_once_per_importer_projection_and_specifier() {
    let (_dir, root) = flow_scope_fixture();
    let spec = root.join("e2e/multi.spec.ts");
    let shared = root.join("support/shared.ts");
    let other = root.join("support/other.ts");
    let files = vec![spec.clone(), shared.clone(), other.clone()];
    let session = AnalysisSession::new(None);
    let requests = vec![
        batch_request(&session, &root, &spec, &files),
        batch_request(&session, &root, &spec, &files),
    ];

    let recorded = Arc::new(Mutex::new(Vec::<(PathBuf, usize, String)>::new()));
    let hook_log = Arc::clone(&recorded);
    let scope_root = root.clone();
    let maps = with_lookup_hook(
        Some(Arc::new(move |path, request, specifier| {
            if path.starts_with(&scope_root) {
                hook_log
                    .lock()
                    .unwrap()
                    .push((path.to_path_buf(), request, specifier.to_string()));
            }
        })),
        || collect_check_fact_batch_with_session(&session, requests),
    );

    let mut wave_lookups = recorded.lock().unwrap().clone();
    wave_lookups.sort();
    assert_eq!(
        wave_lookups,
        vec![
            (spec.clone(), 0, "../support/other".to_string()),
            (spec.clone(), 0, "../support/shared".to_string()),
            (spec.clone(), 0, "@playwright/test".to_string()),
            (spec.clone(), 1, "../support/other".to_string()),
            (spec.clone(), 1, "../support/shared".to_string()),
            (spec.clone(), 1, "@playwright/test".to_string()),
            (shared.clone(), 0, "@playwright/test".to_string()),
            (shared.clone(), 1, "@playwright/test".to_string()),
        ]
    );
    assert_eq!(maps.len(), 2);
    for map in &maps {
        assert!(map
            .ts
            .get(&spec)
            .and_then(|f| f.playwright_test_flow.as_ref())
            .is_some());
        assert!(map
            .ts
            .get(&shared)
            .and_then(|f| f.fixture_initializers.as_ref())
            .is_some());
        assert!(map.ts.contains_key(&other));
    }
}

#[test]
fn independent_lookups_overlap_on_multi_worker_pool() {
    let (_dir, root) = flow_scope_fixture();
    let spec = root.join("e2e/multi.spec.ts");
    let shared = root.join("support/shared.ts");
    let other = root.join("support/other.ts");
    let files = vec![spec.clone(), shared, other];
    let session = AnalysisSession::new(None);
    let request = batch_request(&session, &root, &spec, &files);

    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(2)
        .build()
        .unwrap();
    let state = Arc::new((Mutex::new((0usize, 0usize)), Condvar::new()));
    let hook_state = Arc::clone(&state);
    let spec_path = spec.clone();

    let no_hook_maps = with_lookup_hook(None, || {
        collect_check_fact_batch_with_session(
            &session,
            vec![batch_request(&session, &root, &spec, &files)],
        )
    });
    assert_eq!(no_hook_maps.len(), 1);

    with_lookup_hook(
        Some(Arc::new(move |path, _request, specifier| {
            if path != spec_path || !matches!(specifier, "../support/shared" | "../support/other") {
                return;
            }
            let (lock, cvar) = &*hook_state;
            let mut counts = lock.lock().unwrap();
            counts.0 += 1;
            counts.1 = counts.1.max(counts.0);
            cvar.notify_all();
            while counts.1 < 2 {
                let (next, timeout) = cvar.wait_timeout(counts, Duration::from_secs(2)).unwrap();
                counts = next;
                if timeout.timed_out() {
                    break;
                }
            }
            counts.0 -= 1;
        })),
        || {
            pool.install(|| collect_check_fact_batch_with_session(&session, vec![request]));
        },
    );

    let (_, max_concurrent) = *state.0.lock().unwrap();
    assert_eq!(
        max_concurrent, 2,
        "independent support lookups in a wave should run concurrently across workers"
    );
}

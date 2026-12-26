// ── shared app-selector-occurrences cache (CheckFactMap) ─────────────────

/// Regression test: `CheckFactMap::get_or_compute_app_selector_occurrences`
/// must call `compute` at most once per distinct `scan_html_ids` key — this
/// is what actually makes `no-mistakes check` dedupe the app-wide selector
/// scan across `playwright::rules::check_with_facts` and
/// `forbidden_dependencies`'s `DepGraph` build (previously each paid the
/// full scan independently). Asserting on the *returned value* alone
/// wouldn't prove this — a non-caching implementation returns the same
/// value too, just by recomputing it; asserting on the call count does.
#[test]
fn get_or_compute_app_selector_occurrences_caches_per_scan_html_ids_key() {
    use crate::codebase::check_facts::CheckFactMap;
    use crate::codebase::dependencies::graph::TsFactLookup;
    use crate::playwright::selectors::AppSelector;
    use std::sync::atomic::{AtomicUsize, Ordering};

    let facts = CheckFactMap::default();
    let calls = AtomicUsize::new(0);
    let compute = || -> anyhow::Result<Vec<AppSelector>> {
        calls.fetch_add(1, Ordering::SeqCst);
        Ok(Vec::new())
    };

    let first = facts
        .get_or_compute_app_selector_occurrences(&cache_settings(), false, &compute)
        .unwrap();
    let second = facts
        .get_or_compute_app_selector_occurrences(&cache_settings(), false, &compute)
        .unwrap();
    assert_eq!(
        calls.load(Ordering::SeqCst),
        1,
        "a second call with the same scan_html_ids key must reuse the cached result, not recompute"
    );
    assert!(
        std::sync::Arc::ptr_eq(&first, &second),
        "cached calls must return the same Arc allocation, not merely an equal value"
    );

    facts
        .get_or_compute_app_selector_occurrences(&cache_settings(), true, &compute)
        .unwrap();
    assert_eq!(
        calls.load(Ordering::SeqCst),
        2,
        "a different scan_html_ids key is a real input to the scan (see doc comment) and must recompute"
    );
}

/// Regression test: a failing `compute` must still be cached (as a `String`,
/// since `anyhow::Error` isn't `Clone`) and reported back through `Result`,
/// not just the success path — and a second call with a failing `compute`
/// must reuse the cached error rather than recomputing (same call-count
/// discipline as the success-path tests above).
#[test]
fn get_or_compute_methods_cache_and_report_compute_errors() {
    use crate::codebase::check_facts::CheckFactMap;
    use crate::codebase::dependencies::graph::TsFactLookup;
    use crate::playwright::selectors::AppSelector;
    use std::sync::atomic::{AtomicUsize, Ordering};

    let facts = CheckFactMap::default();

    let selector_calls = AtomicUsize::new(0);
    let failing_selectors = || -> anyhow::Result<Vec<AppSelector>> {
        selector_calls.fetch_add(1, Ordering::SeqCst);
        anyhow::bail!("selector scan failed")
    };
    let first_error = facts
        .get_or_compute_app_selector_occurrences(&cache_settings(), false, &failing_selectors)
        .unwrap_err();
    assert!(first_error.to_string().contains("selector scan failed"));
    let second_error = facts
        .get_or_compute_app_selector_occurrences(&cache_settings(), false, &failing_selectors)
        .unwrap_err();
    assert!(second_error.to_string().contains("selector scan failed"));
    assert_eq!(
        selector_calls.load(Ordering::SeqCst),
        1,
        "a cached error must not trigger a recompute"
    );

    let text_target_calls = AtomicUsize::new(0);
    let failing_text_targets = || -> anyhow::Result<_> {
        text_target_calls.fetch_add(1, Ordering::SeqCst);
        anyhow::bail!("app text scan failed")
    };
    facts
        .get_or_compute_app_text_targets(&cache_settings(), &failing_text_targets)
        .unwrap_err();
    facts
        .get_or_compute_app_text_targets(&cache_settings(), &failing_text_targets)
        .unwrap_err();
    assert_eq!(text_target_calls.load(Ordering::SeqCst), 1);

    let route_reachable_calls = AtomicUsize::new(0);
    let failing_route_reachable = || -> anyhow::Result<_> {
        route_reachable_calls.fetch_add(1, Ordering::SeqCst);
        anyhow::bail!("route reachability scan failed")
    };
    facts
        .get_or_compute_route_reachable_files(&cache_settings(), &failing_route_reachable)
        .unwrap_err();
    facts
        .get_or_compute_route_reachable_files(&cache_settings(), &failing_route_reachable)
        .unwrap_err();
    assert_eq!(route_reachable_calls.load(Ordering::SeqCst), 1);
}

/// Regression test: `get_or_compute_route_reachable_files` — the cache behind
/// this session's largest measured win (~8s per call on a real monorepo,
/// dropping to ~0 on the second call) — must call `compute` at most once,
/// with no key needed (unlike `app_selector_occurrences`, this scan has no
/// caller-varying input; see the trait doc comment).
#[test]
fn get_or_compute_route_reachable_files_caches_across_calls() {
    use crate::codebase::check_facts::CheckFactMap;
    use crate::codebase::dependencies::graph::TsFactLookup;
    use std::sync::atomic::{AtomicUsize, Ordering};

    let facts = CheckFactMap::default();
    let calls = AtomicUsize::new(0);
    let compute = || -> anyhow::Result<_> {
        calls.fetch_add(1, Ordering::SeqCst);
        Ok(Default::default())
    };

    let first = facts
        .get_or_compute_route_reachable_files(&cache_settings(), &compute)
        .unwrap();
    let second = facts
        .get_or_compute_route_reachable_files(&cache_settings(), &compute)
        .unwrap();
    assert_eq!(
        calls.load(Ordering::SeqCst),
        1,
        "a second call must reuse the cached result, not recompute the reachability scan"
    );
    assert!(
        std::sync::Arc::ptr_eq(&first, &second),
        "cached calls must return the same Arc allocation, not merely an equal value"
    );
}

/// Regression test: `get_or_compute_playwright_routes` and
/// `get_or_compute_app_text_targets` — the two smaller keyless caches added
/// alongside `route_reachable_files` — must each call `compute` at most once.
#[test]
fn get_or_compute_routes_and_app_text_targets_cache_across_calls() {
    use crate::codebase::check_facts::CheckFactMap;
    use crate::codebase::dependencies::graph::TsFactLookup;
    use std::sync::atomic::{AtomicUsize, Ordering};

    let facts = CheckFactMap::default();

    let route_calls = AtomicUsize::new(0);
    let compute_routes = || -> Vec<crate::routes::Route> {
        route_calls.fetch_add(1, Ordering::SeqCst);
        Vec::new()
    };
    facts.get_or_compute_playwright_routes(&cache_settings(), &compute_routes);
    facts.get_or_compute_playwright_routes(&cache_settings(), &compute_routes);
    assert_eq!(
        route_calls.load(Ordering::SeqCst),
        1,
        "a second call must reuse the cached routes, not recompute"
    );

    let text_target_calls = AtomicUsize::new(0);
    let compute_text_targets = || -> anyhow::Result<_> {
        text_target_calls.fetch_add(1, Ordering::SeqCst);
        Ok(Vec::new())
    };
    facts
        .get_or_compute_app_text_targets(&cache_settings(), &compute_text_targets)
        .unwrap();
    facts
        .get_or_compute_app_text_targets(&cache_settings(), &compute_text_targets)
        .unwrap();
    assert_eq!(
        text_target_calls.load(Ordering::SeqCst),
        1,
        "a second call must reuse the cached app text targets, not recompute"
    );
}

#[test]
fn mapped_route_index_is_shared_only_within_one_playwright_app() {
    use crate::playwright::analysis::pipeline_routes::{mapped_index, shared_playwright_routes};
    use crate::playwright::fsutil::VisiblePathSnapshot;
    use std::sync::Arc;

    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/playwright/larch-server"),
    );
    let snapshot = VisiblePathSnapshot::new(&root);
    let settings =
        crate::playwright::config::test_support::load_settings(&root, None, &[], None).unwrap();
    let plan = GraphBuildPlan {
        playwright_routes: true,
        ..Default::default()
    };
    let config = root.join("next.config.ts");
    let facts = collect_ts_facts_with_context(
        std::slice::from_ref(&config),
        plan.ts_fact_plan(),
        &ts_fact_context_for_plan(&root, plan),
    );
    let routes = shared_playwright_routes(&root, &settings, Some(&facts), &snapshot);
    let index = |routes: &[crate::routes::Route]| {
        mapped_index(&root, &settings, Some(&facts), routes, &snapshot)
    };
    assert!(!index(&[]).uses_config("/market"));
    let first = index(&routes);
    assert!(first.uses_config("/market"));
    assert_eq!(first.next_config.as_deref(), Some(config.as_path()));
    assert!(Arc::ptr_eq(&first, &index(&routes)));

    let mut other = settings;
    other.frontend_root = "other/app".into();
    let sibling = mapped_index(&root, &other, Some(&facts), &routes, &snapshot);
    assert!(!sibling.uses_config("/market"));
}

#[test]
fn graph_build_plan_playwright_selectors_enabled_in_all() {
    let plan = GraphBuildPlan::all();
    assert!(plan.playwright_selectors);
}

#[test]
fn graph_build_plan_playwright_selectors_from_allowed() {
    let allowed: HashSet<EdgeKind> = [EdgeKind::Selector].into();
    let plan = GraphBuildPlan::from_allowed(Some(&allowed));
    assert!(plan.playwright_selectors);
    assert!(!plan.playwright_routes);
    assert!(!plan.imports);
}

#[test]
fn graph_build_plan_playwright_selectors_not_set_by_default() {
    let plan = GraphBuildPlan::default();
    assert!(!plan.playwright_selectors);
}

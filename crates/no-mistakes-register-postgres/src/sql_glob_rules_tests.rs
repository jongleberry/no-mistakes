use crate::{source_store_for_files, PostgresFindings, PreparedRuleContext, RuleFinding};
use no_mistakes_core::codebase::check_facts::{CheckFactMap, SqlFactContext};
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_core::config::v2::{load_v2_config, NoMistakesConfig};
use no_mistakes_core::diagnostics::{self, InvocationObserver};
use std::path::{Path, PathBuf};
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc, Barrier,
};

const APPLICATIONS: usize = 16;
const RULE: &str = "postgres-explicit-columns";
const METRIC: &str = "tests.sql_rule.application_observers";

fn config() -> (PathBuf, NoMistakesConfig) {
    let root = normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/check/sql-policy-effort"),
    );
    let mut config = load_v2_config(&root, Some(&root.join("low-report.yml"))).unwrap();
    let application = config
        .rules
        .iter()
        .find(|rule| rule.rule == RULE)
        .unwrap()
        .clone();
    config.rules = (0..APPLICATIONS)
        .map(|index| {
            let mut rule = application.clone();
            rule.name = Some(format!("observed-{index}"));
            rule
        })
        .collect();
    (root, config)
}

fn run(
    context: PreparedRuleContext<'_>,
    barrier: &Barrier,
    missing: &AtomicUsize,
    workers: &AtomicUsize,
) -> anyhow::Result<Vec<RuleFinding>> {
    crate::sql_glob_rules::run_sql_rule_with_glob_filters::<serde_yaml::Value, ()>(
        context,
        RULE,
        |_| Ok(()),
        |_| (&[], &[]),
        |_: &Path, _: &(), _: &[PathBuf], _: &SourceStore, _: &dyn SqlFactContext, _rule| {
            // Every pair blocks until another worker steals an application. Do not
            // assert here: assertions after the join cannot strand a barrier peer.
            barrier.wait();
            if let Some(index) = rayon::current_thread_index() {
                workers.fetch_or(1 << index, Ordering::SeqCst);
            }
            if let Some(observer) = diagnostics::current() {
                observer.increment(METRIC, 1);
            } else {
                missing.fetch_add(1, Ordering::SeqCst);
            }
            Ok(PostgresFindings::default())
        },
    )
}

fn count(observer: &InvocationObserver) -> u64 {
    observer.snapshot().work.get(METRIC).copied().unwrap_or(0)
}

#[test]
fn sql_glob_applications_propagate_observers_and_isolate_disabled_requests() {
    let (root, config) = config();
    assert_eq!(config.rule_applications(RULE).len(), APPLICATIONS);
    let sources = source_store_for_files(&[]);
    let facts = CheckFactMap::default();
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(2)
        .build()
        .unwrap();
    let barrier = Barrier::new(2);
    let missing = AtomicUsize::new(0);
    let workers = AtomicUsize::new(0);
    let invoke = || {
        run(
            PreparedRuleContext::new(&root, &config, &[], &sources, &facts),
            &barrier,
            &missing,
            &workers,
        )
    };

    let observer = InvocationObserver::new(true);
    let result = pool.install(|| diagnostics::with_observer(Some(Arc::clone(&observer)), invoke));
    assert!(result.unwrap().is_empty());
    assert_eq!(
        workers.load(Ordering::SeqCst),
        3,
        "both pool workers must participate"
    );
    assert_eq!(missing.load(Ordering::SeqCst), 0);
    assert_eq!(count(&observer), APPLICATIONS as u64);
    assert!(pool
        .broadcast(|_| diagnostics::current().is_none())
        .into_iter()
        .all(|clear| clear));

    let unrelated = InvocationObserver::new(true);
    let result = pool.install(|| {
        diagnostics::with_observer(Some(Arc::clone(&unrelated)), || {
            let result = diagnostics::with_observer(None, invoke);
            // The disabled request restores its caller's independent observer.
            assert!(diagnostics::current().is_some_and(|active| Arc::ptr_eq(&active, &unrelated)));
            result
        })
    });
    assert!(result.unwrap().is_empty());
    assert_eq!(missing.load(Ordering::SeqCst), APPLICATIONS);
    assert_eq!(count(&observer), APPLICATIONS as u64);
    assert_eq!(count(&unrelated), 0);
    assert!(pool
        .broadcast(|_| diagnostics::current().is_none())
        .into_iter()
        .all(|clear| clear));

    let next = InvocationObserver::new(true);
    let result = pool.install(|| diagnostics::with_observer(Some(Arc::clone(&next)), invoke));
    assert!(result.unwrap().is_empty());
    assert_eq!(count(&next), APPLICATIONS as u64);
    assert_eq!(count(&observer), APPLICATIONS as u64);
    assert_eq!(count(&unrelated), 0);
    assert_eq!(missing.load(Ordering::SeqCst), APPLICATIONS);
    assert!(pool
        .broadcast(|_| diagnostics::current().is_none())
        .into_iter()
        .all(|clear| clear));
}

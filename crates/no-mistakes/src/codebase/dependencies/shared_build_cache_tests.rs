use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct TestKey {
    generation: u64,
    id: u8,
}

impl SharedBuildCacheKey for TestKey {
    fn generation(&self) -> u64 {
        self.generation
    }
}

fn test_key(id: u8) -> TestKey {
    TestKey { generation: 0, id }
}

#[test]
fn graph_universe_key_shares_identity_only_after_an_exact_universe_match() {
    let a = PathBuf::from("/repo/a.ts");
    let b = PathBuf::from("/repo/b.ts");
    let files = graph::GraphFiles::from_files(vec![b, a.clone()]);

    let first = GraphFileUniverseKey::new(&files, 0, 0);
    let second = GraphFileUniverseKey::new(&files, 0, 0);
    assert_eq!(first, second);
    assert_ne!(
        GraphFileUniverseKey::new(&files, 0, 0),
        GraphFileUniverseKey::new(&files, 1, 0)
    );
    assert_ne!(
        GraphFileUniverseKey::new(&files, 0, 0),
        GraphFileUniverseKey::new(&files, 0, 1),
        "lazy facts are a resolver input even when the file universe is unchanged"
    );

    let mut rebuilt = graph::GraphFiles::from_files(files.all().to_vec());
    assert_ne!(
        GraphFileUniverseKey::new(&files, 0, 0),
        GraphFileUniverseKey::new(&rebuilt, 0, 0),
        "independently constructed copies must not share a key before exact comparison"
    );
    assert!(files.same_universe_content(&rebuilt));
    rebuilt.share_universe_identity_from(&files);
    assert_eq!(
        GraphFileUniverseKey::new(&files, 0, 0),
        GraphFileUniverseKey::new(&rebuilt, 0, 0),
        "the cache-sharing proof explicitly joins one universe identity cohort"
    );
    let changed = graph::GraphFiles::from_files(vec![a]);
    assert_ne!(
        GraphFileUniverseKey::new(&files, 0, 0),
        GraphFileUniverseKey::new(&changed, 0, 0)
    );
}

#[test]
fn graph_universe_key_constructor_does_not_clone_path_lists() {
    let source = include_str!("shared_graph_cache.rs");
    let constructor = source
        .split("impl GraphFileUniverseKey")
        .nth(1)
        .and_then(|body| body.split("impl EffectiveGraphPlanKey").next())
        .expect("GraphFileUniverseKey impl");
    assert!(!constructor.contains("to_vec()"));
    assert!(!constructor.contains(".sort("));
    assert!(constructor.contains("universe_identity"));
    assert!(!constructor.contains("content_fingerprint"));
}

#[test]
fn memoizes_successful_and_failed_builds() {
    let cache = SharedBuildCache::<TestKey, u8>::default();
    assert_eq!(*cache.get_or_build(test_key(1), || Ok(7)).unwrap(), 7);
    assert_eq!(*cache.get_or_build(test_key(1), || Ok(9)).unwrap(), 7);

    let first = cache
        .get_or_build(test_key(2), || anyhow::bail!("first failure"))
        .unwrap_err();
    let second = cache.get_or_build(test_key(2), || Ok(9)).unwrap_err();
    assert_eq!(first.to_string(), "first failure");
    assert_eq!(second.to_string(), "first failure");
    assert_eq!(cache.build_count(), 2);

    let (first, built) = cache.get_or_build_status(test_key(3), || Ok(1)).unwrap();
    assert_eq!(*first, 1);
    assert!(built);
    let (second, built) = cache.get_or_build_status(test_key(3), || Ok(2)).unwrap();
    assert_eq!(*second, 1);
    assert!(!built);
}

#[test]
fn concurrent_callers_run_one_build() {
    let cache = std::sync::Arc::new(SharedBuildCache::<TestKey, u8>::default());
    let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let threads = (0..8)
        .map(|_| {
            let cache = cache.clone();
            let calls = calls.clone();
            std::thread::spawn(move || {
                cache
                    .get_or_build(test_key(1), || {
                        calls.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        Ok(7)
                    })
                    .unwrap()
            })
        })
        .collect::<Vec<_>>();

    for thread in threads {
        assert_eq!(*thread.join().unwrap(), 7);
    }
    assert_eq!(calls.load(std::sync::atomic::Ordering::Relaxed), 1);
    assert_eq!(cache.build_count(), 1);
}

#[test]
fn bump_generation_drops_entries_and_inflight_results_are_not_reinserted() {
    let cache = std::sync::Arc::new(SharedBuildCache::<TestKey, u8>::default());
    let worker_cache = std::sync::Arc::clone(&cache);
    let (started_tx, started_rx) = std::sync::mpsc::channel();
    let (release_tx, release_rx) = std::sync::mpsc::channel();
    let worker = std::thread::spawn(move || {
        worker_cache.get_or_build(test_key(1), || {
            started_tx.send(()).expect("build start signal");
            release_rx.recv().expect("build release signal");
            Ok(7)
        })
    });

    started_rx.recv().expect("build starts");
    cache.bump_generation();
    assert!(
        cache.entries.lock().expect("entries lock").is_empty(),
        "generation invalidation must drop cached entries"
    );
    release_tx.send(()).expect("release build");
    let value = worker.join().expect("worker joins").unwrap();
    assert_eq!(*value, 7);
    assert!(
        cache.entries.lock().expect("entries lock").is_empty(),
        "a build invalidated while running must not remain cached under its old key"
    );

    let stale = cache.get_or_build(test_key(2), || Ok(9)).unwrap();
    assert_eq!(*stale, 9);
    assert!(
        cache.entries.lock().expect("entries lock").is_empty(),
        "a key generated before invalidation must never enter the cleared cache"
    );
}

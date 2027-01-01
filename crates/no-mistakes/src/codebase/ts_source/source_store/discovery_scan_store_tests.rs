use super::SourceStore;
use crate::codebase::ts_source::FileInventory;
use crate::config::v2::schema::FilesystemConfig;
use crate::diagnostics::InvocationObserver;
use std::path::PathBuf;
use std::sync::Arc;

fn fixture(path: &str) -> PathBuf {
    super::resolve_path_preserving_symlinks(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan")
            .join(path),
    )
}

fn work_count(observer: &InvocationObserver, key: &str) -> u64 {
    observer.snapshot().work.get(key).copied().unwrap_or(0)
}

#[test]
fn uncached_scan_finds_unknown_and_non_utf8_markers_without_retaining_contents() {
    let unknown = fixture("vitest-unindexed-unknown/consumer.custom");
    let binary = fixture("vitest-unindexed-non-utf8/consumer.bin");
    let plain = fixture("vitest-unindexed-unknown/ordinary.test.ts");
    let inventory = Arc::new(FileInventory::from_paths(&[
        unknown.clone(),
        binary.clone(),
        plain.clone(),
    ]));
    let observer = InvocationObserver::new(true);
    let store = SourceStore::new_observed(inventory, Some(Arc::clone(&observer)));

    assert!(
        SourceStore::contains_for_discovery(Some(&store), &unknown, b"import.meta.vitest").unwrap()
    );
    assert!(
        SourceStore::contains_for_discovery(Some(&store), &binary, b"import.meta.vitest").unwrap()
    );
    assert!(
        !SourceStore::contains_for_discovery(Some(&store), &plain, b"import.meta.vitest").unwrap()
    );
    assert_eq!(store.physical_read_count(), 3);
    assert_eq!(work_count(&observer, "source.requests"), 3);
    assert_eq!(work_count(&observer, "source.cache_hits"), 0);
    assert!(store.reads.iter().all(|slot| slot.get().is_none()));
    assert!(store.source_projections.is_empty());
    assert!(store.skipped_sources().is_empty());
}

#[test]
fn cached_files_are_searched_from_store_without_rereading() {
    let unknown = fixture("vitest-unindexed-unknown/consumer.custom");
    let binary = fixture("vitest-unindexed-non-utf8/consumer.bin");
    let plain = fixture("vitest-unindexed-unknown/ordinary.test.ts");
    let inventory = Arc::new(FileInventory::from_paths(&[
        unknown.clone(),
        binary.clone(),
    ]));
    let observer = InvocationObserver::new(true);
    let store = Arc::new(SourceStore::new_observed(
        inventory,
        Some(Arc::clone(&observer)),
    ));

    assert!(store.read_path(&unknown).is_ok());
    assert!(store.read_path(&binary).is_err());
    assert!(store.read_path(&plain).is_ok());
    assert_eq!(store.physical_read_count(), 3);

    assert!(
        SourceStore::contains_for_discovery(Some(&store), &unknown, b"import.meta.vitest").unwrap()
    );
    assert!(
        SourceStore::contains_for_discovery(Some(&store), &binary, b"import.meta.vitest").unwrap()
    );
    assert!(
        !SourceStore::contains_for_discovery(Some(&store), &plain, b"import.meta.vitest").unwrap()
    );
    assert_eq!(store.physical_read_count(), 3);
    assert_eq!(work_count(&observer, "source.cache_hits"), 3);
    assert!(store.source_projections.is_empty());

    let view = store.projection();
    let other_plain = fixture("vitest-unindexed-non-utf8/ordinary.test.ts");
    assert!(
        SourceStore::contains_for_discovery(Some(&view), &unknown, b"import.meta.vitest").unwrap()
    );
    assert!(
        SourceStore::contains_for_discovery(Some(&view), &binary, b"import.meta.vitest").unwrap()
    );
    assert_eq!(store.physical_read_count(), 3);
    assert!(
        !SourceStore::contains_for_discovery(Some(&view), &other_plain, b"import.meta.vitest")
            .unwrap()
    );
    assert_eq!(store.physical_read_count(), 4);
    assert!(view.supplemental_reads.is_empty());
    assert!(store.supplemental_reads.get(&other_plain).is_none());
}

#[test]
fn unreadable_and_skipped_files_record_skip_and_never_count_as_absent() {
    let missing = fixture("vitest-unindexed-unknown/missing.custom");
    let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/shared-facts/fixture/src/unreadable.ts");
    let root = fixture("vitest-unindexed-unknown");
    let skipped = root.join("consumer.custom");
    let inventory = Arc::new(FileInventory::from_paths(&[
        missing.clone(),
        directory.clone(),
        skipped.clone(),
    ]));
    let observer = InvocationObserver::new(true);
    let store = SourceStore::new_observed(inventory, Some(Arc::clone(&observer)));
    store
        .configure_reads(
            &root,
            &FilesystemConfig {
                skip_files: vec!["consumer.custom".into()],
                ..Default::default()
            },
        )
        .unwrap();

    assert!(
        SourceStore::contains_for_discovery(Some(&store), &missing, b"import.meta.vitest").is_err()
    );
    assert!(
        SourceStore::contains_for_discovery(Some(&store), &directory, b"import.meta.vitest")
            .is_err()
    );
    assert!(
        SourceStore::contains_for_discovery(Some(&store), &skipped, b"import.meta.vitest").is_err()
    );
    assert_eq!(store.physical_read_count(), 2);
    assert_eq!(work_count(&observer, "source.read_errors"), 2);

    let recorded = store.skipped_sources();
    assert!(recorded.contains_key(&missing));
    assert!(recorded.contains_key(&directory));
    assert_eq!(recorded[&skipped], "skipped by filesystem.skipFiles");

    // A previously cached read error is reused without another disk read.
    let cached_missing_store = SourceStore::new(Arc::new(FileInventory::from_paths(
        std::slice::from_ref(&missing),
    )));
    assert!(cached_missing_store.read_path(&missing).is_err());
    assert!(SourceStore::contains_for_discovery(
        Some(&cached_missing_store),
        &missing,
        b"import.meta.vitest",
    )
    .is_err());
    assert_eq!(cached_missing_store.physical_read_count(), 1);
    assert!(cached_missing_store
        .skipped_sources()
        .contains_key(&missing));

    // None store scans directly and surfaces errors.
    assert!(SourceStore::contains_for_discovery(None, &skipped, b"import.meta.vitest").unwrap());
    assert!(SourceStore::contains_for_discovery(None, &missing, b"import.meta.vitest").is_err());
}

use super::*;

#[test]
fn aggregate_queue_uses_each_package_alias_when_aliases_conflict() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/check/queue-tsconfig-catalog");
    let fixture = crate::test_support::materialize_saved_fixture(&source);

    let results = run_all(fixture.path().to_path_buf(), None, None).unwrap();

    assert!(
        results.queues.is_empty(),
        "each package's @queues alias must resolve to its own producer and worker: {:#?}",
        results.queues
    );
}

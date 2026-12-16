use super::*;

#[test]
fn loop_evidence_belongs_to_one_send_and_its_innermost_loop() {
    use no_mistakes_dynamodb_engine::facts::{
        DynamoBatchUnprocessedState as Batch, DynamoPaginationState as Page,
        DynamoRetryState as Retry,
    };

    let files = load_facts_in(&fixture_dir("loop-scope"), &[]);
    let operations = |path: &str| &files.iter().find(|f| f.file == path).unwrap().operations;
    let keys = operations("src/keys.ts");
    assert_eq!(
        keys.iter().map(|f| f.in_loop).collect::<Vec<_>>(),
        [true, true, false]
    );
    assert!(keys.iter().all(|f| f.retry == Retry::None));
    let ts = operations("src/loops.ts");
    assert_eq!(ts[1].pagination, Page::BoundedLoop);
    assert_eq!(ts[6].unprocessed, Batch::RetriedFullBatch);
    let rust = operations("src/lib.rs");
    assert_eq!(ts[9].pagination, Page::UnboundedPaginator);
    for op in &ts[10..13] {
        assert_eq!(op.pagination, Page::ContinuationTokenDropped);
    }
    assert_eq!(ts[13].pagination, Page::ContinuationTokenHandled);
    assert_eq!(ts[14].unprocessed, Batch::Unknown);
    assert_eq!(rust[9].pagination, Page::UnboundedPaginator);
    assert_eq!(rust[10].pagination, Page::BoundedLoop);
    assert_eq!(rust[11].pagination, Page::UnboundedPaginator);
    assert_eq!(rust[12].unprocessed, Batch::RetriedFullBatch);
    assert_eq!(rust[13].unprocessed, Batch::Unknown);
    assert_eq!(rust[14].unprocessed, Batch::Unknown);
    assert_eq!(rust[15].pagination, Page::BoundedLoop);
    assert_eq!(rust[16].pagination, Page::SinglePageExplicit);
    assert_eq!(ts[15].retry, Retry::UnboundedLoop);
    assert_eq!(ts[16].pagination, Page::SinglePageExplicit);
    assert_eq!(rust[17].pagination, Page::UnboundedPaginator);
    assert_eq!(rust[18].unprocessed, Batch::Unknown);
    assert!(ts[17..19]
        .iter()
        .all(|op| op.pagination == Page::UnboundedPaginator));
    assert_eq!(rust[5].retry, Retry::BoundedWithBackoff);
    assert_eq!(rust[6].pagination, Page::BoundedLoop);
    for (ops, offset, observed) in [
        (ts, 2, Page::ContinuationTokenDropped),
        (rust, 1, Page::ContinuationTokenHandled),
    ] {
        assert_eq!(ops[8].unprocessed, Batch::Discarded);
        assert_eq!(ops[0].pagination, Page::UnboundedPaginator);
        assert_eq!(ops[offset].pagination, observed);
        assert_eq!(ops[offset + 1].pagination, Page::ContinuationTokenDropped);
        assert_eq!(ops[offset + 2].unprocessed, Batch::HandledOnlyUnprocessed);
        assert_eq!(ops[offset + 2].retry, Retry::UnboundedLoop);
        assert_eq!(ops[offset + 3].retry, Retry::BoundedWithBackoff);
    }
}

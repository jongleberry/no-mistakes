use no_mistakes_dynamodb_engine::{
    extract_file_facts,
    facts::{
        DynamoBatchUnprocessedState as Batch, DynamoPaginationState as Page,
        DynamoRetryState as Retry,
    },
};
use std::path::Path;

#[test]
fn retry_edges_preserve_only_proven_subsets_and_delays() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/loop-scope/src");
    for (file, safe) in [
        (
            "retry-edges.ts",
            &[
                32, 44, 64, 74, 91, 105, 111, 140, 183, 189, 212, 232, 246, 267,
            ][..],
        ),
        ("retry_edges.rs", &[15, 27][..]),
    ] {
        let path = root.join(file);
        let source = std::fs::read_to_string(&path).unwrap();
        let facts = extract_file_facts(&path, file, &source, &[]).unwrap();
        let ops = &facts.operations;
        assert_eq!(ops.len(), if file.ends_with(".ts") { 54 } else { 10 });
        let (batches, pages) = ops.split_at(ops.len() - if file.ends_with(".ts") { 13 } else { 2 });
        for op in batches {
            if safe.contains(&op.line) {
                assert_eq!(op.retry, Retry::BoundedWithBackoff, "{file}:{}", op.line);
                assert_eq!(
                    op.unprocessed,
                    Batch::HandledOnlyUnprocessed,
                    "{file}:{}",
                    op.line
                );
            } else if file.ends_with(".ts") && matches!(op.line, 85 | 163) {
                assert_eq!(op.retry, Retry::BoundedImmediate);
            } else if file.ends_with(".ts") && op.line == 239 {
                assert_eq!(op.unprocessed, Batch::Discarded);
            } else if file.ends_with(".ts") && op.line == 169 {
                assert_eq!(op.retry, Retry::UnboundedLoop);
                assert_eq!(op.unprocessed, Batch::HandledOnlyUnprocessed);
            } else {
                assert_eq!(
                    op.unprocessed,
                    Batch::RetriedFullBatch,
                    "{file}:{}",
                    op.line
                );
            }
        }
        if file.ends_with(".ts") {
            assert_eq!(pages[2].pagination, Page::UnboundedPaginator);
            assert_eq!(pages[3].pagination, Page::BoundedLoop);
            assert_eq!(pages[4].pagination, Page::SinglePageExplicit);
            assert_eq!(pages[5].pagination, Page::SinglePageExplicit);
            for page in &pages[6..9] {
                assert_eq!(
                    page.pagination,
                    Page::UnboundedPaginator,
                    "line {}",
                    page.line
                );
            }
            assert_eq!(pages[9].pagination, Page::SinglePageExplicit);
            assert_eq!(pages[10].pagination, Page::SinglePageExplicit);
            assert_eq!(pages[11].pagination, Page::UnboundedPaginator);
            assert_eq!(pages[12].pagination, Page::BoundedLoop);
        }
        assert_eq!(pages[0].pagination, Page::UnboundedPaginator, "{file}");
        assert_eq!(pages[1].pagination, Page::SinglePageExplicit, "{file}");
    }
}

#[test]
fn timer_backoff_uses_the_binding_visible_at_each_call() {
    let file = "timer-scope.ts";
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/loop-scope/src")
        .join(file);
    let source = std::fs::read_to_string(&path).unwrap();
    let facts = extract_file_facts(&path, file, &source, &[]).unwrap();
    let retries: Vec<_> = facts.operations.iter().map(|op| &op.retry).collect();
    assert_eq!(
        retries,
        [
            &Retry::BoundedWithBackoff,
            &Retry::BoundedImmediate,
            &Retry::BoundedWithBackoff,
            &Retry::BoundedImmediate,
            &Retry::BoundedImmediate,
            &Retry::BoundedImmediate,
        ]
    );
}

#[test]
fn python_retry_exhaustion_uses_the_continuation_after_try() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/retry-exits/writes.py");
    let source = std::fs::read_to_string(&path).unwrap();
    let facts = extract_file_facts(&path, "writes.py", &source, &[]).unwrap();
    assert!(facts.parse_error.is_none() && facts.unresolved_send_lines.is_empty());
    // Neither scan after return is reachable.
    assert_eq!(facts.operations.len(), 2);
    for op in &facts.operations {
        assert_eq!(
            op.operation,
            no_mistakes_dynamodb_engine::facts::DynamoOpKind::BatchWriteItem
        );
        assert_eq!(op.retry, Retry::BoundedWithBackoff);
    }
    assert_eq!(facts.operations[0].retry_exhaustion, Some(Batch::Discarded));
    assert_eq!(facts.operations[1].retry_exhaustion, None);
}

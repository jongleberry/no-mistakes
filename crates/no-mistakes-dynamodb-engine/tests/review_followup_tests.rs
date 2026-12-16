use no_mistakes_dynamodb_engine::{
    extract_file_facts,
    facts::{
        DynamoBatchUnprocessedState as Batch, DynamoOperationFact, DynamoPaginationState as Page,
        DynamoRetryState as Retry,
    },
};
use std::path::Path;

fn operations(fixture: &str, file: &str) -> Vec<DynamoOperationFact> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture")
        .join(fixture)
        .join(file);
    let source = std::fs::read_to_string(&path).unwrap();
    extract_file_facts(&path, file, &source, &[])
        .unwrap()
        .operations
}

#[test]
fn cursor_logging_does_not_handle_pagination() {
    use Page::{ContinuationTokenDropped as Dropped, ContinuationTokenHandled as Handled};
    let operations = operations("cursor-logging", "returns.ts");
    assert_eq!(
        operations
            .iter()
            .map(|op| op.pagination)
            .collect::<Vec<_>>(),
        [Dropped, Dropped, Dropped, Handled, Handled, Dropped, Handled, Dropped, Handled],
    );
}

#[test]
fn function_scoped_var_guard_tracks_the_queue_declaration() {
    let operations = operations("var-retry-guard", "retries.ts");
    assert_eq!(operations[0].unprocessed, Batch::HandledOnlyUnprocessed);
    assert_eq!(operations[0].retry, Retry::BoundedWithBackoff);
    for op in &operations[1..] {
        assert_ne!(op.unprocessed, Batch::HandledOnlyUnprocessed);
    }
}

#[test]
fn only_guaranteed_restoration_covers_every_edge_after_a_child_loop() {
    let operations = operations("retry-restoration", "retries.ts");
    assert_eq!(operations[0].unprocessed, Batch::HandledOnlyUnprocessed);
    assert_eq!(operations[0].retry, Retry::BoundedWithBackoff);
    for op in &operations[1..] {
        assert_eq!(op.unprocessed, Batch::Unknown);
    }
}

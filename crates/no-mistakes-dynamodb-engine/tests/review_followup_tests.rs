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

#[test]
fn child_calls_preserve_only_proven_batch_subsets() {
    let operations = operations("devin-review", "retries.ts");
    assert_eq!(
        operations
            .iter()
            .map(|op| op.unprocessed)
            .collect::<Vec<_>>(),
        [
            Batch::Unknown,
            Batch::HandledOnlyUnprocessed,
            Batch::Unknown,
            Batch::Unknown,
            Batch::HandledOnlyUnprocessed,
            Batch::Unknown,
        ],
    );
}

#[test]
fn pagination_preserves_response_origins_and_cursor_return_evidence() {
    use Page::{ContinuationTokenDropped as Dropped, ContinuationTokenHandled as Handled};
    let operations = operations("devin-review", "returns.ts");
    assert_eq!(
        operations[..15]
            .iter()
            .map(|op| op.ambiguous_pagination_response)
            .collect::<Vec<_>>(),
        [
            true, true, false, false, false, false, false, false, false, false, false, false,
            false, false, false
        ],
    );
    assert_eq!(
        operations[4..17]
            .iter()
            .map(|op| op.pagination)
            .collect::<Vec<_>>(),
        [
            Handled,
            Dropped,
            Handled,
            Dropped,
            Dropped,
            Dropped,
            Handled,
            Handled,
            Page::Unknown,
            Page::Unknown,
            Dropped,
            Dropped,
            Handled,
        ],
    );
    assert!(operations[17..19]
        .iter()
        .all(|op| op.ambiguous_pagination_response));
    assert_eq!(operations[19].pagination, Handled);
    assert!(operations[20].ambiguous_pagination_response);
    assert_eq!(operations[21].pagination, Page::SinglePageExplicit);
}

#[test]
fn a_braced_switch_break_does_not_leak_scopes_into_the_next_function() {
    let operations = operations("devin-switch-crash", "returns.ts");
    assert_eq!(operations.len(), 1);
    assert_eq!(operations[0].pagination, Page::ContinuationTokenDropped);
}

#[test]
fn a_switch_break_preserves_both_possible_try_and_catch_origins() {
    let operations = operations("devin-switch-catch", "returns.ts");
    assert!(operations[0].ambiguous_pagination_response);
    assert_eq!(operations[1].pagination, Page::SinglePageExplicit);
    assert!(operations[3].ambiguous_pagination_response);
    assert_eq!(operations[4].pagination, Page::ContinuationTokenHandled);
    assert!(operations[5..7]
        .iter()
        .all(|op| op.ambiguous_pagination_response));
    assert_eq!(operations[7].pagination, Page::ContinuationTokenHandled);
    assert_eq!(operations[8].pagination, Page::ContinuationTokenHandled);
    assert_eq!(operations[9].pagination, Page::ContinuationTokenDropped);
    assert_eq!(operations[10].pagination, Page::ContinuationTokenDropped);
    assert_eq!(operations[11].pagination, Page::ContinuationTokenHandled);
    assert!(operations[12].ambiguous_pagination_response);
    assert_eq!(operations[13].pagination, Page::ContinuationTokenDropped);
    assert_eq!(operations[14].pagination, Page::ContinuationTokenHandled);
    assert_eq!(operations[15].pagination, Page::ContinuationTokenDropped);
    assert_eq!(operations[16].pagination, Page::ContinuationTokenHandled);
    assert_eq!(operations[17].pagination, Page::ContinuationTokenHandled);
    assert_eq!(operations[18].pagination, Page::ContinuationTokenDropped);
    assert_eq!(operations[19].pagination, Page::ContinuationTokenHandled);
}

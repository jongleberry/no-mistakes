use no_mistakes_dynamodb_engine::{
    extract_file_facts,
    facts::{DynamoBatchUnprocessedState as Batch, DynamoPaginationState as Page},
};
use std::path::Path;

#[test]
fn mutations_only_invalidate_unconsumed_response_fields() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/response-mutations/pages.ts");
    let source = std::fs::read_to_string(&path).unwrap();
    let facts = extract_file_facts(&path, "pages.ts", &source, &[]).unwrap();
    let ops = facts.operations;
    assert_eq!(ops.len(), 20);
    assert_eq!(ops[0].pagination, Page::SinglePageExplicit);
    assert_eq!(ops[1].pagination, Page::ContinuationTokenDropped);
    assert_eq!(ops[2].pagination, Page::ContinuationTokenDropped);
    assert_eq!(ops[3].pagination, Page::ContinuationTokenDropped);
    assert_eq!(ops[4].unprocessed, Batch::ReturnedToCaller);
    assert_eq!(ops[5].unprocessed, Batch::Discarded);
    assert_eq!(ops[6].unprocessed, Batch::Discarded);
    assert_eq!(ops[7].unprocessed, Batch::ReturnedToCaller);
    assert_eq!(ops[8].pagination, Page::ContinuationTokenDropped);
    assert_eq!(ops[9].pagination, Page::SinglePageExplicit);
    assert_eq!(ops[10].unprocessed, Batch::ReturnedToCaller);
    assert_eq!(ops[11].unprocessed, Batch::ReturnedToCaller);
    assert_eq!(ops[12].unprocessed, Batch::Discarded);
    assert_eq!(ops[13].pagination, Page::ContinuationTokenDropped);
    assert_eq!(ops[14].pagination, Page::ContinuationTokenDropped);
    assert_eq!(ops[15].pagination, Page::ContinuationTokenDropped);
    assert_eq!(ops[16].pagination, Page::ContinuationTokenDropped);
    assert_eq!(ops[17].unprocessed, Batch::RetriedFullBatch);
    assert_eq!(ops[18].pagination, Page::SinglePageExplicit);
    assert_eq!(ops[19].pagination, Page::ContinuationTokenDropped);
}

#[test]
fn python_branch_merges_preserve_uncertainty_about_jitter_and_clients() {
    use no_mistakes_dynamodb_engine::facts::DynamoRetryState;
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture");
    let extract = |file: &str| {
        let path = root.join(file);
        let source = std::fs::read_to_string(&path).unwrap();
        extract_file_facts(&path, file, &source, &[]).unwrap()
    };
    let facts = extract("retry-exhaustion/batch.py");
    let mut ops = facts.operations.iter().rev();
    let proven = DynamoRetryState::BoundedWithBackoff;
    assert_eq!(ops.next().unwrap().retry, proven);
    assert_ne!(ops.next().unwrap().retry, proven);
    let uncertain = extract("python-uncertain-bindings/dynamo_reported.py");
    assert!(!uncertain.unresolved_send_lines.is_empty());
}

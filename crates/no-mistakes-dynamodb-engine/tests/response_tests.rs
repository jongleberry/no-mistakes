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

#[test]
fn bounded_retry_pairs_separate_delay_from_exhaustion() {
    use no_mistakes_dynamodb_engine::facts::DynamoRetryState;
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/retry-review");
    for (file, count) in [("loops.ts", 16), ("loops.go", 12), ("loops.py", 10)] {
        let path = root.join(file);
        let source = std::fs::read_to_string(&path).unwrap();
        let facts = extract_file_facts(&path, file, &source, &[]).unwrap();
        assert_eq!(facts.operations.len(), count, "{file}");
        for (index, op) in facts.operations.iter().enumerate() {
            assert_eq!(
                op.retry,
                DynamoRetryState::BoundedWithBackoff,
                "{file}:{}",
                op.line
            );
            assert_eq!(
                op.retry_exhaustion,
                (index % 2 == 1).then_some(Batch::Discarded),
                "{file}:{}",
                op.line
            );
        }
    }
}

#[test]
fn cursor_presence_requires_the_whole_key() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/cursor-presence/pages.ts");
    let source = std::fs::read_to_string(&path).unwrap();
    let facts = extract_file_facts(&path, "pages.ts", &source, &[]).unwrap();
    let pages: Vec<_> = facts.operations.iter().map(|op| op.pagination).collect();
    assert_eq!(
        pages,
        [
            vec![Page::SinglePageExplicit; 13],
            vec![Page::ContinuationTokenDropped; 5]
        ]
        .concat()
    );
}

#[test]
fn loop_exits_keep_the_cursor_state_before_a_skipped_handoff() {
    use no_mistakes_dynamodb_engine::evaluate::{evaluate_facts, DynamodbAccessSafetyOptions};
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/cursor-presence/loops.ts");
    let source = std::fs::read_to_string(&path).unwrap();
    let facts = extract_file_facts(&path, "loops.ts", &source, &[]).unwrap();
    let output = evaluate_facts(
        "rule",
        &[facts],
        None,
        &DynamodbAccessSafetyOptions::default(),
    )
    .unwrap();
    // Definite findings survive every policy for unanalyzable calls.
    let drops: Vec<_> = output
        .findings
        .iter()
        .filter(|f| f.target.as_deref() == Some("dropped-continuation-token"))
        .map(|f| f.line)
        .collect();
    assert_eq!(drops, [16, 28]);
}

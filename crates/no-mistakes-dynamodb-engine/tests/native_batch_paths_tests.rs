use no_mistakes_dynamodb_engine::{
    extract_file_facts,
    facts::{
        DynamoBatchUnprocessedState as Batch, DynamoOpKind as Kind, DynamoRetryState as Retry,
    },
};
use std::path::Path;

#[test]
fn native_batch_paths() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/native-retry");
    for file in ["batch.go", "batch.py"] {
        let path = root.join(file);
        let source = std::fs::read_to_string(&path).unwrap();
        let facts = extract_file_facts(&path, file, &source, &[]).unwrap();
        assert!(
            facts.parse_error.is_none() && facts.unresolved_send_lines.is_empty(),
            "{file}"
        );
        let ops = facts.operations;
        let retries: Vec<_> = ops.iter().take(5).map(|op| op.retry).collect();
        assert_eq!(
            retries,
            [
                Retry::BoundedWithBackoff,
                Retry::None,
                Retry::RetryingFullBatch,
                Retry::UnboundedLoop,
                Retry::Unknown
            ],
            "{file}"
        );
        assert_eq!(ops[1].unprocessed, Batch::Discarded);
        if file == "batch.go" {
            assert_eq!(ops[8].operation, Kind::TransactGetItems);
            assert_eq!(ops[9].transaction_targets.len(), 2);
            assert_eq!(ops[10].written_string_attributes["id"], "beta");
            assert_eq!(ops[11].batch_size.known(), Some(&2));
            assert_eq!(ops[12].batch_size.known(), Some(&1));
            assert_eq!(ops[13].unprocessed, Batch::ReturnedToCaller);
            assert_eq!(ops[14].unprocessed, Batch::Discarded);
            assert_eq!(ops[15].unprocessed, Batch::ReturnedToCaller);
        } else {
            assert_eq!(ops[5].retry, Retry::BoundedImmediate);
            assert_eq!(ops[6].unprocessed, Batch::ReturnedToCaller);
            assert_eq!(ops[7].retry, Retry::Unknown);
            assert_eq!(ops[8].retry, Retry::Unknown);
            assert_eq!(ops[9].unprocessed, Batch::ReturnedToCaller);
            assert_eq!(ops[10].unprocessed, Batch::ReturnedToCaller);
        }
    }
}

#[test]
fn pagination_and_single_requests_are_not_batch_retries() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture");
    for file in [
        "go-native/main.go",
        "go-aliases-paginators/paginators.go",
        "python-native/app.py",
        "python-coverage/app.py",
    ] {
        let path = root.join(file);
        let source = std::fs::read_to_string(&path).unwrap();
        let facts = extract_file_facts(&path, file, &source, &[]).unwrap();
        assert!(!facts.operations.is_empty(), "{file}");
        for op in facts.operations {
            if !matches!(op.operation, Kind::BatchGetItem | Kind::BatchWriteItem) {
                assert_eq!(op.unprocessed, Batch::NotApplicable, "{file}:{}", op.line);
                assert_eq!(op.retry, Retry::None, "{file}:{}", op.line);
            }
        }
    }
}

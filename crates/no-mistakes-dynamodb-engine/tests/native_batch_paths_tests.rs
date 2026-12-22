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
                Retry::Unknown,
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

fn review_facts(name: &str) -> no_mistakes_dynamodb_engine::facts::DynamoFileFacts {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture")
        .join(name);
    let source = std::fs::read_to_string(&path).unwrap();
    let facts = extract_file_facts(&path, name, &source, &[]).unwrap();
    assert!(facts.parse_error.is_none());
    facts
}

#[test]
fn native_response_handling_and_retry_bounds() {
    use no_mistakes_dynamodb_engine::evaluate::{evaluate_facts, DynamodbAccessSafetyOptions};
    let options = DynamodbAccessSafetyOptions {
        languages: vec!["go".into(), "python".into()],
        ..Default::default()
    };
    for (name, expected) in [
        (
            "native-review/delivery.go",
            vec![
                Batch::ReturnedToCaller,
                Batch::ReturnedToCaller,
                Batch::HandledOnlyUnprocessed,
                Batch::Discarded,
                Batch::HandledOnlyUnprocessed,
                Batch::HandledOnlyUnprocessed,
                Batch::HandledOnlyUnprocessed,
                Batch::Unknown,
                Batch::HandledOnlyUnprocessed,
                Batch::ReturnedToCaller,
            ],
        ),
        (
            "native-review/delivery.py",
            vec![
                Batch::HandledOnlyUnprocessed,
                Batch::HandledOnlyUnprocessed,
                Batch::Discarded,
                Batch::Unknown,
                Batch::HandledOnlyUnprocessed,
                Batch::HandledOnlyUnprocessed,
                Batch::ReturnedToCaller,
                Batch::Discarded,
                Batch::HandledOnlyUnprocessed,
                Batch::Unknown,
                Batch::ReturnedToCaller,
            ],
        ),
    ] {
        let facts = review_facts(name);
        assert_eq!(
            facts
                .operations
                .iter()
                .map(|op| op.unprocessed)
                .collect::<Vec<_>>(),
            expected,
            "{name}"
        );
        assert_eq!(facts.operations[4].retry, Retry::BoundedWithBackoff);
        let report = evaluate_facts("dynamodb-access-safety", &[facts], None, &options).unwrap();
        for target in ["unproven-retry-bound", "unproven-batch-handling"] {
            assert_eq!(
                report
                    .findings
                    .iter()
                    .filter(|f| f.target.as_deref() == Some(target))
                    .count(),
                if target == "unproven-batch-handling" && name.ends_with(".py") {
                    2
                } else {
                    1
                },
                "{name}"
            );
        }
    }
}

#[test]
fn go_transaction_scalar_types_and_unrelated_receivers() {
    use no_mistakes_dynamodb_engine::evaluate::{evaluate_facts, DynamodbAccessSafetyOptions};
    let options = DynamodbAccessSafetyOptions {
        languages: vec!["go".into()],
        ..Default::default()
    };
    let facts = review_facts("native-review/transactions.go");
    let report = evaluate_facts("dynamodb-access-safety", &[facts], None, &options).unwrap();
    assert_eq!(
        report.findings.iter().map(|f| f.line).collect::<Vec<_>>(),
        [17, 48, 81]
    );
    let writes = review_facts("native-retry/batch.go");
    assert_eq!(writes.operations[10].written_string_attributes.len(), 1);
    let unrelated = review_facts("native-unresolved/store.go");
    assert_eq!(unrelated.unresolved_send_lines, [20, 34, 40, 45]);
}

#[test]
fn nonempty_batch_exits_and_receiver_origins() {
    use Batch::{Discarded, HandledOnlyUnprocessed as Handled, Unknown};
    for (ext, unresolved) in [("go", 14), ("py", 7)] {
        let exits = review_facts(&format!("native-outcomes/exits.{ext}"));
        assert_eq!(
            exits
                .operations
                .iter()
                .map(|op| op.unprocessed)
                .collect::<Vec<_>>(),
            [
                Discarded, Discarded, Discarded, Discarded, Handled, Handled, Handled, Unknown,
                Unknown, Unknown
            ],
            "{ext}"
        );
        let receivers = review_facts(&format!("native-outcomes/receivers.{ext}"));
        assert_eq!(receivers.unresolved_send_lines.len(), unresolved, "{ext}");
    }
}

#[test]
fn exhaustion_and_delay_agree_across_languages() {
    for ext in ["go", "py", "ts"] {
        let facts = review_facts(&format!("retry-exhaustion/batch.{ext}"));
        assert!(facts.unresolved_send_lines.is_empty());
        assert!(facts.operations.len() >= 6);
        for (index, op) in facts.operations.iter().take(6).enumerate() {
            if ext == "ts" || !matches!(index, 2 | 5) {
                assert_eq!(op.retry, Retry::BoundedWithBackoff, "{ext}:{index}");
                assert_eq!(
                    op.retry_exhaustion,
                    (index == 0).then_some(Batch::Discarded)
                );
            }
        }
    }
}

#[test]
fn native_batch_typescript_timer_duration_does_not_change_exhaustion() {
    let facts = review_facts("retry-exhaustion/timers.ts");
    assert!(facts.unresolved_send_lines.is_empty());
    assert_eq!(facts.operations.len(), 14);
    for pair in facts.operations.as_chunks::<2>().0 {
        for op in pair {
            assert_eq!(op.retry, Retry::BoundedWithBackoff, "line {}", op.line);
        }
        assert_eq!(pair[0].retry_exhaustion, None);
        assert_eq!(pair[1].retry_exhaustion, Some(Batch::Discarded));
    }
}

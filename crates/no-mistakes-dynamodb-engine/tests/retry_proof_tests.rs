use no_mistakes_dynamodb_engine::{
    extract_file_facts,
    facts::{
        DynamoBatchUnprocessedState as Batch, DynamoPaginationState as Page,
        DynamoRetryState as Retry,
    },
};
use std::path::Path;

#[test]
fn retry_evidence_survives_only_on_a_continuing_path_to_the_same_request() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/retry-proof/src");
    for file in ["retries.ts", "lib.rs"] {
        let path = root.join(file);
        let source = std::fs::read_to_string(&path).unwrap();
        let facts = extract_file_facts(&path, file, &source, &[]).unwrap();
        let (batches, reads) = facts.operations.split_at(facts.operations.len() - 3);
        assert_eq!(batches[0].retry, Retry::UnboundedLoop, "{file}");
        assert_eq!(batches[1].retry, Retry::UnboundedLoop, "{file}");
        assert_eq!(batches[2].retry, Retry::BoundedWithBackoff, "{file}");
        assert_eq!(batches[3].retry, Retry::BoundedWithBackoff, "{file}");
        assert_eq!(batches[4].retry, Retry::UnboundedLoop, "{file}");
        for op in &batches[5..batches.len() - 1] {
            assert_eq!(op.retry, Retry::BoundedImmediate, "{file}:{}", op.line);
        }
        assert_eq!(
            batches.last().unwrap().unprocessed,
            Batch::RetriedFullBatch,
            "{file}"
        );
        assert_eq!(reads[0].pagination, Page::SinglePageExplicit, "{file}");
        assert_eq!(reads[1].pagination, Page::UnboundedPaginator, "{file}");
        assert_eq!(reads[2].pagination, Page::SinglePageExplicit, "{file}");
    }
}

#[test]
fn continuing_edges_capture_the_last_reaching_write() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/retry-proof/src");
    for file in ["edges.ts", "edges.rs"] {
        let path = root.join(file);
        let source = std::fs::read_to_string(&path).unwrap();
        let facts = extract_file_facts(&path, file, &source, &[]).unwrap();
        let ops = &facts.operations;
        if file == "edges.ts" {
            assert_eq!(ops[0].retry, Retry::UnboundedLoop);
        }
        let [guard, reset, pages] = &ops[ops.len() - 3..] else {
            unreachable!()
        };
        assert_eq!(guard.retry, Retry::UnboundedLoop, "{file}");
        assert_eq!(reset.retry, Retry::BoundedWithBackoff, "{file}");
        assert_eq!(pages.pagination, Page::UnboundedPaginator, "{file}");
    }
}

#[test]
fn subset_must_reach_every_retry_and_cleanup_precedes_the_next_send() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/retry-proof/src");
    for file in ["paths.ts", "paths.rs"] {
        let path = root.join(file);
        let source = std::fs::read_to_string(&path).unwrap();
        let facts = extract_file_facts(&path, file, &source, &[]).unwrap();
        let ops = &facts.operations;
        assert_eq!(ops[0].unprocessed, Batch::RetriedFullBatch, "{file}");
        assert_eq!(ops[1].retry, Retry::BoundedWithBackoff, "{file}");
        let guards = &ops[ops.len() - 3..];
        assert_eq!(guards[0].retry, Retry::UnboundedLoop, "{file}");
        assert_eq!(guards[1].retry, Retry::BoundedWithBackoff, "{file}");
        assert_eq!(guards[2].unprocessed, Batch::RetriedFullBatch, "{file}");
        if file == "paths.ts" {
            assert_eq!(ops[2].pagination, Page::SinglePageExplicit);
        }
    }
}

#[test]
fn a_rust_block_break_can_fall_through_to_the_next_query() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/retry-proof/src/blocks.rs");
    let source = std::fs::read_to_string(&path).unwrap();
    let facts = extract_file_facts(&path, "blocks.rs", &source, &[]).unwrap();
    assert_eq!(facts.operations[0].pagination, Page::UnboundedPaginator);
    assert_eq!(facts.operations[1].pagination, Page::SinglePageExplicit);
}

#[test]
fn only_nonempty_children_with_a_live_cursor_advance_the_parent() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/retry-proof/src");
    for file in ["children.ts", "children.rs"] {
        let path = root.join(file);
        let source = std::fs::read_to_string(&path).unwrap();
        let facts = extract_file_facts(&path, file, &source, &[]).unwrap();
        let ops = &facts.operations;
        assert_eq!(ops.len(), 4);
        assert_eq!(ops[0].pagination, Page::UnboundedPaginator, "{file}");
        assert!(
            ops[1..]
                .iter()
                .all(|op| op.pagination == Page::SinglePageExplicit),
            "{file}"
        );
    }
}

#[test]
fn child_subset_copy_must_run_before_any_break_or_branch() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/retry-proof/src");
    for file in ["optional.ts", "optional.rs"] {
        let path = root.join(file);
        let source = std::fs::read_to_string(&path).unwrap();
        let facts = extract_file_facts(&path, file, &source, &[]).unwrap();
        let ops = &facts.operations;
        assert_eq!(ops[0].unprocessed, Batch::RetriedFullBatch, "{file}");
        assert_eq!(ops[1].unprocessed, Batch::RetriedFullBatch, "{file}");
        assert_eq!(ops[2].retry, Retry::BoundedWithBackoff, "{file}");
    }
}

use no_mistakes_dynamodb_engine::facts::{DynamoOpKind, DynamoPaginationState};
use no_mistakes_dynamodb_engine::ts::extract_ts_file_facts;
use std::path::PathBuf;

fn fixture_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/local-clients")
}

fn load_facts(
    rel: &str,
    wrappers: &[String],
) -> no_mistakes_dynamodb_engine::facts::DynamoFileFacts {
    let path = fixture_dir().join(rel);
    let source = std::fs::read_to_string(&path).unwrap();
    extract_ts_file_facts(&path, rel, &source, wrappers)
}

fn op_lines(facts: &no_mistakes_dynamodb_engine::facts::DynamoFileFacts) -> Vec<usize> {
    facts.operations.iter().map(|op| op.line).collect()
}

#[test]
fn repro_resolves_factory_and_guarded_map_lookup() {
    let facts = load_facts("repro/sample.ts", &[]);
    assert!(facts.parse_error.is_none());
    assert_eq!(facts.unresolved_send_lines, [] as [usize; 0]);
    let lines: Vec<_> = facts
        .operations
        .iter()
        .map(|op| (op.line, op.operation))
        .collect();
    assert_eq!(
        lines,
        [(6, DynamoOpKind::GetItem), (8, DynamoOpKind::GetItem)]
    );
}

#[test]
fn factories_resolve_proven_and_keep_rejected_unresolved() {
    let facts = load_facts("factories.ts", &[]);
    assert!(facts.parse_error.is_none());
    assert_eq!(
        op_lines(&facts),
        [33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 50, 51]
    );
    let scan_lines: Vec<_> = facts
        .operations
        .iter()
        .filter(|op| op.operation == DynamoOpKind::Scan)
        .map(|op| op.line)
        .collect();
    assert_eq!(scan_lines, [50, 51]);
    let mut expected_unresolved = vec![52];
    expected_unresolved.extend(111..=127);
    expected_unresolved.extend([147, 151, 152, 153, 167, 168, 169]);
    assert_eq!(facts.unresolved_send_lines, expected_unresolved);
}

#[test]
fn maps_resolve_guarded_non_null_optional_and_reject_unsafe_cases() {
    let facts = load_facts("maps.ts", &[]);
    assert!(facts.parse_error.is_none());
    assert_eq!(
        op_lines(&facts),
        [
            23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 38, 43, 48, 50, 51, 52, 55, 57, 58, 59, 60,
            61, 65, 73, 76
        ]
    );
    let query_opt = facts.operations.iter().find(|op| op.line == 65).unwrap();
    assert_eq!(query_opt.operation, DynamoOpKind::Query);
    assert_eq!(
        query_opt.pagination,
        DynamoPaginationState::SinglePageExplicit,
        "optional-chain Query must track returned response through FlowIndex"
    );
    assert_eq!(
        facts.unresolved_send_lines,
        [
            74, 79, 80, 81, 82, 83, 86, 88, 93, 95, 97, 100, 103, 106, 109, 110, 113, 120, 123,
            126, 133, 143, 167, 168, 169, 172
        ]
    );
}

#[test]
fn objects_and_javascript_and_wrapped_behave_as_direct_bindings() {
    let obj_facts = load_facts("objects.ts", &[]);
    assert!(obj_facts.parse_error.is_none());
    assert_eq!(
        op_lines(&obj_facts),
        [19, 20, 22, 23, 26, 28, 30, 34, 43, 44, 45, 48, 52, 55, 164]
    );
    assert_eq!(
        obj_facts.unresolved_send_lines,
        [
            36, 37, 58, 59, 61, 63, 69, 72, 75, 78, 81, 83, 86, 89, 90, 93, 99, 103, 104, 108, 109,
            114, 115, 119, 123, 124, 126, 127, 129, 139, 147, 155
        ]
    );

    let js_facts = load_facts("javascript.cjs", &[]);
    assert!(js_facts.parse_error.is_none());
    let js_ops: Vec<_> = js_facts
        .operations
        .iter()
        .map(|op| (op.line, op.operation))
        .collect();
    assert_eq!(
        js_ops,
        [
            (9, DynamoOpKind::GetItem),
            (10, DynamoOpKind::GetItem),
            (13, DynamoOpKind::GetItem),
            (15, DynamoOpKind::GetItem),
            (18, DynamoOpKind::Scan),
        ]
    );
    assert_eq!(js_facts.unresolved_send_lines, [19]);

    let wrap_facts = load_facts("wrapped/wrapped.ts", &["wrappedDynamo".to_owned()]);
    assert!(wrap_facts.parse_error.is_none());
    let wrapped_ops: Vec<_> = wrap_facts
        .operations
        .iter()
        .map(|op| (op.line, op.operation, op.via_wrapper.as_deref()))
        .collect();
    assert_eq!(
        wrapped_ops,
        [
            (9, DynamoOpKind::GetItem, Some("wrappedDynamo")),
            (11, DynamoOpKind::GetItem, Some("wrappedDynamo")),
            (12, DynamoOpKind::GetItem, Some("wrappedDynamo")),
            (13, DynamoOpKind::GetItem, Some("wrappedDynamo")),
            (16, DynamoOpKind::Scan, Some("wrappedDynamo")),
        ]
    );
    assert_eq!(wrap_facts.unresolved_send_lines, [17]);
}

#[test]
fn edges_and_eval_scope_cover_remaining_forms() {
    let edges = load_facts("edges.ts", &[]);
    assert!(edges.parse_error.is_none());
    assert_eq!(
        op_lines(&edges),
        [26, 27, 29, 31, 35, 39, 43, 51, 53, 55, 59, 68, 79]
    );
    assert_eq!(
        edges.unresolved_send_lines,
        [28, 30, 37, 40, 46, 48, 57, 71, 74, 76, 82, 83]
    );

    let eval_facts = load_facts("eval-scope.ts", &[]);
    assert!(eval_facts.parse_error.is_none());
    assert!(eval_facts.operations.is_empty());
    assert_eq!(eval_facts.unresolved_send_lines, [8]);
}

#[test]
fn ordinary_code_using_client_stays_clean() {
    let facts = load_facts("ordinary.ts", &[]);
    assert!(facts.parse_error.is_none());
    assert_eq!(
        facts.unresolved_send_lines,
        [] as [usize; 0],
        "ordinary code using client without returning one must stay clean: {:?}",
        facts.unresolved_send_lines
    );
    assert_eq!(
        op_lines(&facts),
        [25, 29, 34, 40, 43, 46, 63, 65, 67, 84, 86, 88, 98, 105, 116, 117, 126, 142, 145, 172]
    );
}

#[test]
fn inline_edges_cover_getters_spreads_and_this_safety() {
    let facts = load_facts("inline-edges.ts", &[]);
    assert!(facts.parse_error.is_none());
    assert_eq!(op_lines(&facts), [49, 97]);
    assert_eq!(
        facts.unresolved_send_lines,
        [13, 15, 18, 20, 21, 22, 23, 24, 25, 41, 43, 45, 46, 47, 48, 50, 52, 82]
    );
}

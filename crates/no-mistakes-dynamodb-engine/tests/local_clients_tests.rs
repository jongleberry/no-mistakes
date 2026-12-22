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
fn repro_8527_resolves_lazy_singleton_and_lazy_map() {
    let facts = load_facts("repro-8527/sample.ts", &[]);
    assert!(facts.parse_error.is_none());
    assert_eq!(facts.unresolved_send_lines, [] as [usize; 0]);
    let lines: Vec<_> = facts
        .operations
        .iter()
        .map(|op| (op.line, op.operation))
        .collect();
    assert_eq!(
        lines,
        [(12, DynamoOpKind::GetItem), (18, DynamoOpKind::GetItem)]
    );
}

#[test]
fn lazy_vars_collections_async_and_classes() {
    let vars = load_facts("lazy-vars.ts", &[]);
    assert!(vars.parse_error.is_none());
    assert_eq!(
        op_lines(&vars),
        [14, 15, 24, 25, 33, 34, 39, 40, 48, 49, 55, 56, 57]
    );
    let var_scans: Vec<_> = vars
        .operations
        .iter()
        .filter(|op| op.operation == DynamoOpKind::Scan)
        .map(|op| op.line)
        .collect();
    assert_eq!(var_scans, [15, 25, 34, 40, 49, 56]);
    assert_eq!(vars.unresolved_send_lines, [68, 75, 87, 94, 102]);

    let colls = load_facts("lazy-collections.ts", &[]);
    assert!(colls.parse_error.is_none());
    assert_eq!(
        op_lines(&colls),
        [15, 16, 25, 26, 27, 38, 39, 49, 50, 60, 61, 62, 63, 73, 74]
    );
    let coll_scans: Vec<_> = colls
        .operations
        .iter()
        .filter(|op| op.operation == DynamoOpKind::Scan)
        .map(|op| op.line)
        .collect();
    assert_eq!(coll_scans, [16, 27, 39, 50, 61, 74]);
    assert_eq!(colls.unresolved_send_lines, [86, 93, 100, 102, 111, 118]);

    let async_facts = load_facts("lazy-async.ts", &[]);
    assert!(async_facts.parse_error.is_none());
    assert_eq!(op_lines(&async_facts), [14, 15, 16, 29, 30, 42, 43, 50, 51]);
    let async_scans: Vec<_> = async_facts
        .operations
        .iter()
        .filter(|op| op.operation == DynamoOpKind::Scan)
        .map(|op| op.line)
        .collect();
    assert_eq!(async_scans, [15, 30, 43, 51]);
    assert_eq!(async_facts.unresolved_send_lines, [56, 59, 74, 83, 90]);

    let classes = load_facts("lazy-classes.ts", &[]);
    assert!(classes.parse_error.is_none());
    assert_eq!(
        op_lines(&classes),
        [17, 19, 22, 26, 27, 40, 41, 52, 53, 58, 68, 69]
    );
    let class_scans: Vec<_> = classes
        .operations
        .iter()
        .filter(|op| op.operation == DynamoOpKind::Scan)
        .map(|op| op.line)
        .collect();
    assert_eq!(class_scans, [22, 27, 41, 53, 69]);
    assert_eq!(classes.unresolved_send_lines, [79, 92, 101, 115]);
}

#[test]
fn factories_resolve_proven_and_keep_rejected_unresolved() {
    let facts = load_facts("factories.ts", &[]);
    assert!(facts.parse_error.is_none());
    assert_eq!(
        op_lines(&facts),
        [33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 50, 51, 114, 115, 116, 119]
    );
    let scan_lines: Vec<_> = facts
        .operations
        .iter()
        .filter(|op| op.operation == DynamoOpKind::Scan)
        .map(|op| op.line)
        .collect();
    assert_eq!(scan_lines, [50, 51]);
    let mut expected_unresolved = vec![52, 111, 112, 113, 117, 118];
    expected_unresolved.extend(120..=127);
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
        [19, 20, 22, 23, 26, 28, 30, 34, 43, 44, 45, 48, 52, 55, 58, 164]
    );
    assert_eq!(
        obj_facts.unresolved_send_lines,
        [
            36, 37, 59, 61, 63, 69, 72, 75, 78, 81, 83, 86, 89, 90, 93, 99, 103, 104, 108, 109,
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
        [26, 27, 29, 31, 35, 39, 43, 51, 53, 55, 59, 68, 79, 82]
    );
    assert_eq!(
        edges.unresolved_send_lines,
        [28, 30, 37, 40, 46, 48, 57, 71, 74, 76, 83]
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

#[test]
fn lazy_guards_that_prove_nothing_stay_unresolved() {
    let facts = load_facts("lazy-guards.ts", &[]);
    assert!(facts.parse_error.is_none());
    let scans: Vec<_> = facts
        .operations
        .iter()
        .filter(|op| op.operation == DynamoOpKind::Scan)
        .map(|op| op.line)
        .collect();
    assert_eq!(scans, [14, 25]);
    assert_eq!(facts.unresolved_send_lines, [23, 37]);
}

#[test]
fn recursive_methods_terminate_and_prove_nothing() {
    let facts = load_facts("lazy-recursion.ts", &[]);
    assert!(facts.parse_error.is_none());
    assert_eq!(
        facts.unresolved_send_lines,
        [13, 25, 29, 32, 43, 54, 92, 107]
    );
    assert_eq!(op_lines(&facts), [119]);
}

#[test]
fn private_writes_through_other_receivers_count() {
    let facts = load_facts("lazy-aliases.ts", &[]);
    assert!(facts.parse_error.is_none());
    assert_eq!(facts.unresolved_send_lines, [14, 26, 37, 46, 55, 64, 87]);
    assert_eq!(op_lines(&facts), [79, 80, 99, 100, 116]);
}

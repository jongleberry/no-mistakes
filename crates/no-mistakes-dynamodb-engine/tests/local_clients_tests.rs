use no_mistakes_dynamodb_engine::facts::DynamoOpKind;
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

#[test]
fn repro_resolves_factory_and_guarded_map_lookup() {
    let facts = load_facts("repro/sample.ts", &[]);
    assert!(facts.parse_error.is_none());
    assert!(
        facts.unresolved_send_lines.is_empty(),
        "{:?}",
        facts.unresolved_send_lines
    );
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
    let op_lines: Vec<_> = facts.operations.iter().map(|op| op.line).collect();
    for expected in [33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 50, 51] {
        assert!(
            op_lines.contains(&expected),
            "missing op on line {expected}: {op_lines:?}"
        );
    }
    for expected_scan in [50, 51] {
        assert!(
            facts
                .operations
                .iter()
                .any(|op| op.line == expected_scan && op.operation == DynamoOpKind::Scan),
            "expected Scan on line {expected_scan}"
        );
    }
    assert!(
        facts.unresolved_send_lines.contains(&52),
        "dynamic command on proven factory"
    );
    for rejected in 111..=127 {
        assert!(
            facts.unresolved_send_lines.contains(&rejected),
            "expected unresolved on line {rejected}: {:?}",
            facts.unresolved_send_lines
        );
    }
    assert!(
        facts.unresolved_send_lines.contains(&147),
        "redeclared var factory"
    );
    for dyn_unproven in [151, 152, 153] {
        assert!(
            facts.unresolved_send_lines.contains(&dyn_unproven),
            "dynamicCmd on unproven factory line {dyn_unproven}: {:?}",
            facts.unresolved_send_lines
        );
    }
    for clean in [135, 136, 142] {
        assert!(!op_lines.contains(&clean), "unexpected op on line {clean}");
        assert!(
            !facts.unresolved_send_lines.contains(&clean),
            "unexpected unresolved on line {clean}"
        );
    }
}

#[test]
fn maps_resolve_guarded_non_null_optional_and_reject_unsafe_cases() {
    let facts = load_facts("maps.ts", &[]);
    assert!(facts.parse_error.is_none());
    let op_lines: Vec<_> = facts.operations.iter().map(|op| op.line).collect();
    for expected in [
        23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 38, 43, 48, 55, 57, 58, 59, 60, 61, 65, 73, 76,
    ] {
        assert!(
            op_lines.contains(&expected),
            "missing op on line {expected}: {op_lines:?}"
        );
    }
    assert!(
        facts.unresolved_send_lines.contains(&74),
        "dynamic command on guarded map client"
    );
    let query_opt = facts.operations.iter().find(|op| op.line == 65).unwrap();
    assert_eq!(query_opt.operation, DynamoOpKind::Query);
    assert_eq!(
        query_opt.pagination,
        no_mistakes_dynamodb_engine::facts::DynamoPaginationState::SinglePageExplicit,
        "optional-chain Query must track returned response through FlowIndex"
    );
    for rejected in [
        79, 80, 81, 82, 83, 86, 88, 93, 95, 97, 100, 103, 106, 109, 110, 113, 120, 123, 126, 133,
        143,
    ] {
        assert!(
            facts.unresolved_send_lines.contains(&rejected),
            "expected unresolved on line {rejected}: {:?}",
            facts.unresolved_send_lines
        );
    }
    for clean in [157, 163] {
        assert!(!op_lines.contains(&clean), "unexpected op on line {clean}");
        assert!(
            !facts.unresolved_send_lines.contains(&clean),
            "unexpected unresolved on line {clean}"
        );
    }
    for dyn_unproven in [167, 168, 169] {
        assert!(
            facts.unresolved_send_lines.contains(&dyn_unproven),
            "dynamicCmd on unproven map line {dyn_unproven}: {:?}",
            facts.unresolved_send_lines
        );
    }
}

#[test]
fn objects_and_javascript_and_wrapped_behave_as_direct_bindings() {
    let obj_facts = load_facts("objects.ts", &[]);
    assert!(obj_facts.parse_error.is_none());
    let obj_ops: Vec<_> = obj_facts.operations.iter().map(|op| op.line).collect();
    for expected in [19, 20, 22, 23, 26, 28, 30, 34, 43, 44, 45, 48, 52, 55] {
        assert!(
            obj_ops.contains(&expected),
            "missing obj op on line {expected}: {obj_ops:?}"
        );
    }
    assert!(!obj_ops.contains(&35) && !obj_facts.unresolved_send_lines.contains(&35));
    for rejected in [
        36, 37, 58, 59, 61, 63, 69, 72, 75, 78, 81, 83, 86, 89, 90, 93, 99, 103, 104, 108, 109,
    ] {
        assert!(
            obj_facts.unresolved_send_lines.contains(&rejected),
            "expected unresolved on objects.ts:{rejected}: {:?}",
            obj_facts.unresolved_send_lines
        );
    }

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
    for op in &wrap_facts.operations {
        assert_eq!(
            op.via_wrapper.as_deref(),
            Some("wrappedDynamo"),
            "line {}",
            op.line
        );
    }
    assert_eq!(wrap_facts.unresolved_send_lines, [17]);
}

#[test]
fn edges_and_eval_scope_cover_remaining_forms() {
    let edges = load_facts("edges.ts", &[]);
    assert!(edges.parse_error.is_none());
    let edge_ops: Vec<_> = edges.operations.iter().map(|op| op.line).collect();
    for expected in [26, 27, 29, 31, 35, 39, 43, 51, 53, 55, 59, 68, 79] {
        assert!(
            edge_ops.contains(&expected),
            "missing edge op on line {expected}: {edge_ops:?}"
        );
    }
    for rejected in [28, 30, 37, 40, 46, 48, 57, 71, 74, 76, 82] {
        assert!(
            edges.unresolved_send_lines.contains(&rejected),
            "expected unresolved on edges.ts:{rejected}: {:?}",
            edges.unresolved_send_lines
        );
    }

    let eval_facts = load_facts("eval-scope.ts", &[]);
    assert!(eval_facts.parse_error.is_none());
    assert!(eval_facts.operations.is_empty());
    assert_eq!(eval_facts.unresolved_send_lines, [8]);
}

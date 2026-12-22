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
fn wrapped_fallbacks_and_property_replacements() {
    let wrappers = vec!["wrappedDynamo".to_owned(), "wrappedDynamoB".to_owned()];
    let facts = load_facts("wrapped/fallbacks-and-writes.ts", &wrappers);
    assert!(facts.parse_error.is_none());
    let ops: Vec<_> = facts
        .operations
        .iter()
        .map(|op| (op.line, op.operation, op.via_wrapper.as_deref()))
        .collect();
    assert_eq!(
        ops,
        vec![
            (15, DynamoOpKind::Scan, None),
            (16, DynamoOpKind::Query, None),
            (17, DynamoOpKind::GetItem, None),
            (21, DynamoOpKind::Scan, None),
            (22, DynamoOpKind::GetItem, None),
            (26, DynamoOpKind::Scan, None),
            (27, DynamoOpKind::GetItem, None),
            (31, DynamoOpKind::Scan, None),
            (32, DynamoOpKind::GetItem, None),
            (37, DynamoOpKind::GetItem, Some("wrappedDynamo")),
            (42, DynamoOpKind::Scan, None),
            (43, DynamoOpKind::GetItem, None),
            (47, DynamoOpKind::Scan, None),
            (48, DynamoOpKind::GetItem, None),
            (52, DynamoOpKind::Scan, None),
            (53, DynamoOpKind::GetItem, None),
            (57, DynamoOpKind::GetItem, Some("wrappedDynamo")),
            (61, DynamoOpKind::GetItem, Some("wrappedDynamo")),
            (67, DynamoOpKind::Scan, None),
            (68, DynamoOpKind::GetItem, None),
            (73, DynamoOpKind::Scan, None),
            (74, DynamoOpKind::Query, None),
            (75, DynamoOpKind::GetItem, None),
            (80, DynamoOpKind::Scan, None),
            (81, DynamoOpKind::Query, None),
            (82, DynamoOpKind::GetItem, None),
            (87, DynamoOpKind::Scan, None),
            (88, DynamoOpKind::GetItem, None),
            (94, DynamoOpKind::GetItem, Some("wrappedDynamo")),
            (99, DynamoOpKind::Scan, None),
            (100, DynamoOpKind::GetItem, None),
            (104, DynamoOpKind::Scan, None),
            (105, DynamoOpKind::GetItem, None),
            (109, DynamoOpKind::GetItem, Some("wrappedDynamo")),
            (114, DynamoOpKind::Scan, None),
            (115, DynamoOpKind::GetItem, None),
            (120, DynamoOpKind::Scan, None),
            (121, DynamoOpKind::GetItem, None),
            (126, DynamoOpKind::GetItem, Some("wrappedDynamo")),
            (131, DynamoOpKind::Scan, None),
            (132, DynamoOpKind::GetItem, None),
            (135, DynamoOpKind::Scan, None),
            (136, DynamoOpKind::GetItem, None),
            (151, DynamoOpKind::GetItem, None),
            (152, DynamoOpKind::Scan, None),
            (157, DynamoOpKind::GetItem, None),
            (158, DynamoOpKind::Scan, None),
            (162, DynamoOpKind::GetItem, None),
            (163, DynamoOpKind::Scan, None),
            (167, DynamoOpKind::GetItem, None),
            (168, DynamoOpKind::Scan, None),
            (172, DynamoOpKind::GetItem, None),
            (173, DynamoOpKind::Scan, None),
            (177, DynamoOpKind::GetItem, None),
            (178, DynamoOpKind::Scan, None),
            (182, DynamoOpKind::GetItem, Some("wrappedDynamo")),
            (186, DynamoOpKind::GetItem, Some("wrappedDynamo")),
            (190, DynamoOpKind::GetItem, Some("wrappedDynamo")),
            (194, DynamoOpKind::GetItem, Some("wrappedDynamo")),
            (198, DynamoOpKind::GetItem, Some("wrappedDynamo")),
        ]
    );
    assert_eq!(
        facts.unresolved_send_lines,
        vec![18, 23, 28, 33, 76, 83, 89, 140, 141, 146, 153, 203]
    );
}

#[test]
fn unknown_maps_and_passthrough_factories_report_only_with_evidence() {
    let facts = load_facts("unknown-sources.ts", &[]);
    assert!(facts.parse_error.is_none());
    let op_lines: Vec<_> = facts
        .operations
        .iter()
        .map(|op| (op.line, op.operation))
        .collect();
    assert_eq!(op_lines, vec![(112, DynamoOpKind::PaginateQuery)]);
    assert_eq!(
        facts.unresolved_send_lines,
        vec![
            36, 37, 38, 39, 42, 43, 46, 49, 50, 53, 56, 59, 64, 65, 68, 71, 72, 75, 78, 81, 84, 87,
            90, 94, 96, 97, 103, 104, 105, 109, 113, 117, 124, 128, 129, 130, 131, 132, 133, 134,
            135, 145, 149, 153, 156, 162, 166, 170, 174, 177, 180, 183, 186, 187, 202, 206, 209,
            211, 213, 215, 217, 219, 221, 223, 225, 227, 229, 231, 232, 235, 237, 238, 241, 242,
            244, 245, 246, 248, 250, 252, 253, 256, 261, 263, 265, 267, 272, 274, 275, 276, 278,
            283, 285, 287, 300, 305, 310,
        ]
    );

    let js_facts = load_facts("unknown-sources-js.cjs", &[]);
    assert!(js_facts.parse_error.is_none());
    assert!(js_facts.operations.is_empty());
    assert_eq!(
        js_facts.unresolved_send_lines,
        vec![8, 13, 14, 15, 21, 22, 23]
    );
}

#[test]
fn ordinary_maps_and_generic_helpers_stay_clean() {
    let facts = load_facts("ordinary-maps.ts", &[]);
    assert!(facts.parse_error.is_none());
    assert_eq!(
        facts.unresolved_send_lines,
        [] as [usize; 0],
        "ordinary Maps/repos/caches must stay clean: {:?}",
        facts.unresolved_send_lines
    );
    let ops: Vec<_> = facts
        .operations
        .iter()
        .map(|op| (op.line, op.operation))
        .collect();
    assert_eq!(
        ops,
        vec![(65, DynamoOpKind::GetItem), (68, DynamoOpKind::Query)]
    );

    let js_facts = load_facts("ordinary-maps-js.cjs", &[]);
    assert!(js_facts.parse_error.is_none());
    assert!(js_facts.operations.is_empty());
    assert_eq!(js_facts.unresolved_send_lines, [] as [usize; 0]);
}

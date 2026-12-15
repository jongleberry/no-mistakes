use no_mistakes_dynamodb_engine::evaluate::{
    evaluate_facts, DynamoScanAllowEntry, DynamoWarningPolicy, DynamodbAccessSafetyOptions,
};
use no_mistakes_dynamodb_engine::extract_file_facts;
use no_mistakes_dynamodb_engine::facts::{DynamoFileFacts, StaticValue};
use no_mistakes_dynamodb_engine::schema::DynamoSchema;
use std::path::PathBuf;

fn load_round3_fixture() -> (DynamoSchema, Vec<DynamoFileFacts>) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/review-regressions");
    let schema_path = root.join("schema.json");
    let schema = DynamoSchema::parse_str(
        &schema_path,
        &std::fs::read_to_string(&schema_path).unwrap(),
    )
    .unwrap();
    let mut facts = Vec::new();
    for file in ["src/ts_round3_fixes.ts", "src/rust_round3_fixes.rs"] {
        let full = root.join(file);
        let source = std::fs::read_to_string(&full).unwrap();
        facts.extend(extract_file_facts(
            &full,
            file,
            &source,
            &["custom_exec".to_owned()],
        ));
    }
    (schema, facts)
}

#[test]
fn round3_ts_and_rust_fixes_cover_all_blocking_and_devin_findings() {
    let (schema, facts) = load_round3_fixture();
    let opts = DynamodbAccessSafetyOptions {
        warnings: DynamoWarningPolicy::Ignore,
        custom_wrappers: vec!["custom_exec".to_owned()],
        allow_scans: vec![
            DynamoScanAllowEntry {
                file: Some("src/rust_round3_fixes.rs".into()),
                glob: None,
                table: Some("orders".into()),
                reason: "allowed orders scan".into(),
            },
            DynamoScanAllowEntry {
                file: Some("src/rust_round3_fixes.rs".into()),
                glob: None,
                table: Some("archived_orders".into()),
                reason: "allowed archive scan".into(),
            },
        ],
        ..Default::default()
    };
    let out = evaluate_facts("dynamodb-access-safety", &facts, Some(&schema), &opts).unwrap();

    let ts_findings = |target: &str| -> Vec<usize> {
        out.findings
            .iter()
            .filter(|f| f.file == "src/ts_round3_fixes.ts" && f.target.as_deref() == Some(target))
            .map(|f| f.line)
            .collect()
    };

    // Spread & dynamic scalar override regressions: only resolved spread (line 28) & post-spread (line 37) fire.
    let gsi_lines = ts_findings("gsi-strong-read");
    assert_eq!(gsi_lines, vec![28, 37], "TS gsi-strong-read: {gsi_lines:?}");

    // TS transaction primary-key identity: Put+Update (line 61) and dynamic extra attr + Delete (line 79) fire;
    // undeclared table Put+Put (lines 70-76) does not.
    let ts_dups = ts_findings("duplicate-transaction-target");
    assert_eq!(ts_dups, vec![61, 79], "TS tx dups: {ts_dups:?}");

    // TS lexical client scope, block reassignments, for-init assignment, for-of shadow, and nested scan.
    let ts_scans = ts_findings("scan");
    assert_eq!(
        ts_scans,
        vec![125, 132, 141, 147, 154],
        "TS scans: {ts_scans:?}"
    );

    // Rust regressions evaluated WITHOUT allow_scans so scans from sibling_real_repo_scan, nested calls,
    // match guards, and branch-override scans are all directly observed.
    let raw_opts = DynamodbAccessSafetyOptions {
        warnings: DynamoWarningPolicy::Ignore,
        custom_wrappers: vec!["custom_exec".to_owned()],
        ..Default::default()
    };
    let raw_out =
        evaluate_facts("dynamodb-access-safety", &facts, Some(&schema), &raw_opts).unwrap();
    let rs_findings = |out: &no_mistakes_dynamodb_engine::evaluate::DynamodbEvaluationOutput,
                       target: &str|
     -> Vec<usize> {
        out.findings
            .iter()
            .filter(|f| f.file == "src/rust_round3_fixes.rs" && f.target.as_deref() == Some(target))
            .map(|f| f.line)
            .collect()
    };

    assert!(rs_findings(&raw_out, "gsi-strong-read").is_empty());
    assert!(rs_findings(&raw_out, "invalid-index").is_empty());

    // Rust op fact inspection for set_filter_expression(None), set_limit(None), set_table_name(Some(dyn)).
    let rs_ops = &facts
        .iter()
        .find(|f| f.file == "src/rust_round3_fixes.rs")
        .unwrap()
        .operations;
    let dyn_query = rs_ops.iter().find(|op| op.line == 39).unwrap();
    assert_eq!(dyn_query.filter_expression, StaticValue::Unknown);
    assert_eq!(dyn_query.limit, StaticValue::Unknown);
    assert_eq!(dyn_query.table, StaticValue::Unknown);

    // With allow_scans only permitting ("orders", "archived_orders"), dynamic override at line 56 still fires scan!
    let allowed_scans = rs_findings(&out, "scan");
    assert_eq!(
        allowed_scans,
        vec![56],
        "dynamic table override must defeat branch allow_scans: {allowed_scans:?}"
    );

    // Without allow_scans, unrelated non_sdk_mod::fake_scan and block-shadowed helper stay silent,
    // while dynamic override (56), sibling_real_repo_scan (232), 3 nested scans (241, 250, 256), and match guard (265) fire.
    let all_rs_scans = rs_findings(&raw_out, "scan");
    assert_eq!(
        all_rs_scans,
        vec![56, 232, 241, 250, 256, 265],
        "Rust scans: {all_rs_scans:?}"
    );

    // Transaction duplicates: Put+Update (78) and two-branch dup (105); mutually exclusive clean_tx does not.
    let rs_dups = rs_findings(&raw_out, "duplicate-transaction-target");
    assert_eq!(rs_dups, vec![78, 105], "Rust tx dups: {rs_dups:?}");

    // Awaited async block tail return does not fire discarded-unprocessed-items; discarded async block (292) does.
    let rs_discarded = rs_findings(&raw_out, "discarded-unprocessed-items");
    assert_eq!(
        rs_discarded,
        vec![292],
        "Rust discarded async block: {rs_discarded:?}"
    );
}

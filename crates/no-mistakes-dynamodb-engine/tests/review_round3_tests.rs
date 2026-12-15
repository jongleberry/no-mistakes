use no_mistakes_dynamodb_engine::evaluate::{
    evaluate_facts, DynamoScanAllowEntry, DynamoWarningPolicy, DynamodbAccessSafetyOptions,
};
use no_mistakes_dynamodb_engine::extract_file_facts;
use no_mistakes_dynamodb_engine::facts::{DynamoFileFacts, DynamoOpKind, StaticValue};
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

    // Spread & dynamic scalar override regressions: only resolved spread (line 29) & post-spread (line 38) fire.
    let gsi_lines = ts_findings("gsi-strong-read");
    assert_eq!(gsi_lines, vec![29, 38], "TS gsi-strong-read: {gsi_lines:?}");
    let ts_kce = ts_findings("invalid-key-condition");
    assert_eq!(
        ts_kce,
        vec![343, 401],
        "expected invalid-key-condition only on bad literal pk (343) and joined wrong key alias (401): {ts_kce:?}"
    );
    let ts_idx = ts_findings("invalid-index");
    assert_eq!(
        ts_idx,
        vec![416],
        "expected invalid-index from mixed Scan/Query IIFE: {ts_idx:?}"
    );

    // TS transaction primary-key identity: Put+Update (line 62) and dynamic extra attr + Delete (line 85) fire;
    // undeclared table Put+Put does not.
    let ts_dups = ts_findings("duplicate-transaction-target");
    assert_eq!(ts_dups, vec![62, 85], "TS tx dups: {ts_dups:?}");

    // TS lexical client scope, block reassignments, for-init assignment, for-of shadow, nested scan,
    // uncalled helper isolation (180), differing-input Scan branch join (215), guarded IIFE scan (319),
    // mixed Scan/Query IIFE (416), IIFE try/return/finally pending return scan (448),
    // caught throw scan (555), switch default/no-default scans (572, 584), loop break/continue (614, 626, 640),
    // and switch-hoisted `var` scans (670, 679), continue-then-break (711),
    // first-iteration for-update break (727), finally-after-switch return (743),
    // finally-after-uncaught-throw (758), and finally-before-loop-break (774);
    // while(true) continue+Query break (659), returning-if-arm,
    // try/finally Query replacement (432), and all-return switch (600) stay silent.
    let ts_scans = ts_findings("scan");
    assert_eq!(
        ts_scans,
        vec![
            136, 143, 152, 158, 165, 180, 215, 319, 416, 448, 506, 555, 572, 584, 614, 626, 640,
            670, 679, 711, 727, 743, 758, 774, 793, 808,
        ],
        "TS scans: {ts_scans:?}"
    );

    let warn_opts = DynamodbAccessSafetyOptions {
        warnings: DynamoWarningPolicy::Report,
        custom_wrappers: vec!["custom_exec".to_owned()],
        ..Default::default()
    };
    let warn_out =
        evaluate_facts("dynamodb-access-safety", &facts, Some(&schema), &warn_opts).unwrap();
    let post_read_lines: Vec<usize> = warn_out
        .findings
        .iter()
        .filter(|f| {
            f.file == "src/ts_round3_fixes.ts"
                && f.target.as_deref() == Some("post-read-filtering")
                && f.line >= 682
        })
        .map(|f| f.line)
        .collect();
    assert_eq!(
        post_read_lines,
        vec![692],
        "multiline pk\\nAND\\nsk (683) must not emit post-read-filtering, BETWEEN (692) must: {post_read_lines:?}"
    );

    let ts_allow_opts = DynamodbAccessSafetyOptions {
        warnings: DynamoWarningPolicy::Ignore,
        custom_wrappers: vec!["custom_exec".to_owned()],
        allow_scans: vec![DynamoScanAllowEntry {
            file: Some("src/ts_round3_fixes.ts".into()),
            glob: None,
            table: Some("orders".into()),
            reason: "allowed orders TS scan".into(),
        }],
        ..Default::default()
    };
    let ts_allow_out = evaluate_facts(
        "dynamodb-access-safety",
        &facts,
        Some(&schema),
        &ts_allow_opts,
    )
    .unwrap();
    let allowed_scan_iife: Vec<(&str, usize)> = ts_allow_out
        .findings
        .iter()
        .filter(|f| f.file == "src/ts_round3_fixes.ts" && f.line == 416)
        .filter_map(|f| f.target.as_deref().map(|t| (t, f.line)))
        .collect();
    assert_eq!(
        allowed_scan_iife,
        vec![("invalid-index", 416)],
        "allowed Scan in mixed IIFE must still report invalid Query index: {allowed_scan_iife:?}"
    );

    let ts_ops = &facts
        .iter()
        .find(|f| f.file == "src/ts_round3_fixes.ts")
        .unwrap()
        .operations;
    let joined_scan = ts_ops.iter().find(|op| op.line == 215).unwrap();
    assert_eq!(joined_scan.table, StaticValue::Known("orders".into()));
    let spread_batch = ts_ops
        .iter()
        .find(|op| op.operation == DynamoOpKind::BatchGetItem)
        .unwrap();
    assert_eq!(spread_batch.batch_size, StaticValue::Known(2));
    assert_eq!(spread_batch.table, StaticValue::Known("orders".into()));
    assert_eq!(
        ts_ops.iter().find(|op| op.line == 244).unwrap().limit,
        StaticValue::Known(1)
    );
    assert_eq!(
        ts_ops.iter().find(|op| op.line == 256).unwrap().limit,
        StaticValue::Known(1)
    );
    assert_eq!(
        ts_ops.iter().find(|op| op.line == 291).unwrap().limit,
        StaticValue::Known(1)
    );
    assert_eq!(
        ts_ops.iter().find(|op| op.line == 305).unwrap().limit,
        StaticValue::Known(1)
    );
    assert!(
        ts_findings("dropped-continuation-token").is_empty(),
        "shared/preserved Limit: 1 must not trigger dropped-continuation-token: {:?}",
        ts_findings("dropped-continuation-token")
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
    // while dynamic override (56), sibling_real_repo_scan (232), 3 nested scans (241, 250, 256),
    // match guard (265), super-qualified client (304), and nested fn block-use client (311) fire.
    let all_rs_scans = rs_findings(&raw_out, "scan");
    assert_eq!(
        all_rs_scans,
        vec![56, 232, 241, 250, 256, 265, 304, 311],
        "Rust scans: {all_rs_scans:?}"
    );

    // Transaction duplicates: Put+Update (78), two-branch dup (105), and truncated >16-branch tx with
    // unconditional Put+Delete (482); mutually exclusive clean_tx and clean-17th-branch tx2 do not fire.
    let rs_dups = rs_findings(&raw_out, "duplicate-transaction-target");
    assert_eq!(rs_dups, vec![78, 105, 482], "Rust tx dups: {rs_dups:?}");
    assert_eq!(
        rs_findings(&raw_out, "invalid-key-condition"),
        vec![428, 434],
        "expected invalid-key-condition after index_name / set_index_name overrides"
    );
    assert!(
        rs_ops
            .iter()
            .filter(|op| op.operation == DynamoOpKind::TransactWriteItems)
            .any(|op| op.transaction_branches_truncated),
        "expected truncated transaction branch flag on over-16-branch tx"
    );

    // Awaited async block tail return does not fire discarded-unprocessed-items; discarded async block (292) does.
    let rs_discarded = rs_findings(&raw_out, "discarded-unprocessed-items");
    assert_eq!(
        rs_discarded,
        vec![292],
        "Rust discarded async block: {rs_discarded:?}"
    );
}

#[test]
fn partial_key_condition_validation_handles_uncertain_aliases() {
    use no_mistakes_dynamodb_engine::key_condition::check_key_condition_with_uncertainty;
    use std::collections::BTreeMap;

    let names = BTreeMap::from([("#pk".into(), "pk".into())]);
    assert!(
        !check_key_condition_with_uncertainty(
            "pk > :p AND #sk = :s",
            &names,
            true,
            "pk",
            Some("sk")
        )
        .valid
    );
    assert!(
        !check_key_condition_with_uncertainty("pk = :p AND #a = :s", &names, true, "pk", None)
            .valid
    );
    assert!(
        !check_key_condition_with_uncertainty("pk = :p AND #a > :s", &names, true, "pk", None)
            .valid
    );
    assert!(
        !check_key_condition_with_uncertainty(
            "#a = :p AND #a > :s",
            &names,
            true,
            "pk",
            Some("sk")
        )
        .valid
    );
    assert!(
        !check_key_condition_with_uncertainty(
            "#a > :1 AND #b < :2",
            &names,
            true,
            "pk",
            Some("sk")
        )
        .valid
    );
    let ok = check_key_condition_with_uncertainty(
        "#pk = :p AND #sk = :s",
        &names,
        true,
        "pk",
        Some("sk"),
    );
    assert!(ok.valid && ok.has_sort_key_condition);
    let two_unknown =
        check_key_condition_with_uncertainty("#a = :p AND #b > :s", &names, true, "pk", Some("sk"));
    assert!(two_unknown.valid && two_unknown.has_sort_key_condition);
}

#[test]
fn optional_query_setters_replace_or_clear_prior_values() {
    let file = "src/scalar_setters.rs";
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/review-regressions")
        .join(file);
    let source = std::fs::read_to_string(&path).unwrap();
    let facts = extract_file_facts(&path, file, &source, &[]);
    let ops = &facts.unwrap().operations;
    let [known, dynamic] = ops.as_slice() else {
        panic!("expected two query operations");
    };
    assert_eq!(known.index_name, StaticValue::Known("by-customer".into()));
    assert_eq!(
        known.key_condition_expression,
        StaticValue::Known("customerId = :c".into())
    );
    assert_eq!(
        known.filter_expression,
        StaticValue::Known("active = :a".into())
    );
    assert_eq!(known.consistent_read, StaticValue::Unknown);
    assert_eq!(known.limit, StaticValue::Known(3));
    assert_eq!(dynamic.index_name, StaticValue::Unknown);
    assert!(dynamic.index_name_uncertain);
    assert!(dynamic.expression_attribute_names.is_empty());
    assert!(!dynamic.expression_attribute_names_uncertain);
}

use no_mistakes_dynamodb_engine::evaluate::{
    evaluate_facts, DynamoScanAllowEntry, DynamoWarningPolicy, DynamodbAccessSafetyOptions,
};
use no_mistakes_dynamodb_engine::extract_file_facts;
use no_mistakes_dynamodb_engine::facts::{DynamoFileFacts, DynamoOpKind, StaticValue};
use no_mistakes_dynamodb_engine::schema::DynamoSchema;
use std::path::{Path, PathBuf};

fn regressions_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/review-regressions")
}

fn load_facts(root: &Path, wrappers: &[String]) -> Vec<DynamoFileFacts> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(root.join("src"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    paths.sort();
    paths
        .into_iter()
        .filter_map(|path| {
            let rel = path
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            let source = std::fs::read_to_string(&path).unwrap();
            extract_file_facts(&path, &rel, &source, wrappers)
        })
        .collect()
}

#[test]
fn review_regressions_cover_dynamic_index_fingerprints_scopes_and_receivers() {
    let root = regressions_root();
    let schema_path = root.join("schema.json");
    let schema = DynamoSchema::parse_str(
        &schema_path,
        &std::fs::read_to_string(&schema_path).unwrap(),
    )
    .unwrap();
    let facts = load_facts(&root, &[]);
    let opts = DynamodbAccessSafetyOptions {
        warnings: DynamoWarningPolicy::Advise,
        max_transact_items: 2,
        ..Default::default()
    };
    let out = evaluate_facts("dynamodb-access-safety", &facts, Some(&schema), &opts).unwrap();

    let ts_idx = facts
        .iter()
        .find(|f| f.file == "src/index_and_fingerprints.ts")
        .unwrap();
    assert!(!out.findings.iter().any(|f| {
        f.file == "src/index_and_fingerprints.ts"
            && f.line <= 20
            && f.target.as_deref() == Some("invalid-key-condition")
    }));
    assert!(!out.advisories.iter().any(|f| {
        f.file == "src/index_and_fingerprints.ts"
            && f.line <= 20
            && f.target.as_deref() == Some("post-read-filtering")
    }));
    assert!(out.findings.iter().any(|f| {
        f.file == "src/index_and_fingerprints.ts"
            && (21..=30).contains(&f.line)
            && f.target.as_deref() == Some("invalid-key-condition")
    }));

    assert!(out.findings.iter().any(|f| {
        f.file == "src/index_and_fingerprints.ts"
            && (62..=72).contains(&f.line)
            && f.target.as_deref() == Some("invalid-key-condition")
    }));
    assert!(!out.findings.iter().any(|f| {
        f.file == "src/index_and_fingerprints.ts"
            && f.line >= 73
            && f.target.as_deref() == Some("invalid-key-condition")
    }));

    let cjs_scans: Vec<usize> = out
        .findings
        .iter()
        .filter(|f| f.file == "src/cjs_require.cjs" && f.target.as_deref() == Some("scan"))
        .map(|f| f.line)
        .collect();
    assert_eq!(
        cjs_scans,
        vec![8],
        "expected CJS SDK scan at line 8 only: {cjs_scans:?}"
    );

    let dup_lines: Vec<usize> = out
        .findings
        .iter()
        .filter(|f| {
            f.file == "src/index_and_fingerprints.ts"
                && f.target.as_deref() == Some("duplicate-transaction-target")
        })
        .map(|f| f.line)
        .collect();
    assert_eq!(
        dup_lines.len(),
        1,
        "expected only matching canonical object keys to collide: {dup_lines:?}"
    );
    assert!(
        dup_lines[0] >= 50,
        "unexpected collision at line {}",
        dup_lines[0]
    );
    assert!(ts_idx
        .operations
        .iter()
        .any(|op| op.operation == DynamoOpKind::TransactWriteItems));

    let scope_scans: Vec<usize> = out
        .findings
        .iter()
        .filter(|f| f.file == "src/imports_and_scopes.ts" && f.target.as_deref() == Some("scan"))
        .map(|f| f.line)
        .collect();
    assert_eq!(
        scope_scans.len(),
        2,
        "only namespace and aliased AWS ScanCommand should emit scan: {scope_scans:?}"
    );
    assert!(!out
        .findings
        .iter()
        .any(|f| f.file == "src/imports_and_scopes.ts" && (f.line <= 10 || f.line >= 18)));

    let rust_findings = |target: &str| -> Vec<usize> {
        out.findings
            .iter()
            .filter(|f| f.file == "src/rust_regressions.rs" && f.target.as_deref() == Some(target))
            .map(|f| f.line)
            .collect()
    };
    let rs_scans = rust_findings("scan");
    assert_eq!(
        rs_scans.len(),
        1,
        "only Repo.ddb scan should fire, not OtherClient: {rs_scans:?}"
    );
    assert!((18..=24).contains(&rs_scans[0]));

    let rs_kce = rust_findings("invalid-key-condition");
    assert_eq!(
        rs_kce.len(),
        1,
        "only set_index_name(None) should check base key: {rs_kce:?}"
    );
    assert!(rs_kce[0] >= 39);

    assert!(rust_findings("duplicate-transaction-target").is_empty());
    assert!(rust_findings("oversized-batch").is_empty());

    let rs_dropped = rust_findings("dropped-continuation-token");
    assert_eq!(
        rs_dropped.len(),
        1,
        "Ok(res).map(|_| ()) must not satisfy returns_raw_query: {rs_dropped:?}"
    );
    assert!((111..=125).contains(&rs_dropped[0]));

    let before_use_scans: Vec<usize> = out
        .findings
        .iter()
        .filter(|f| {
            f.file == "src/rust_struct_before_use.rs" && f.target.as_deref() == Some("scan")
        })
        .map(|f| f.line)
        .collect();
    assert_eq!(
        before_use_scans,
        vec![27],
        "expected only DeclaredAbove.ddb scan before use import, not UnrelatedRepo: {before_use_scans:?}"
    );
}

#[test]
fn key_condition_and_options_validation_cover_edge_branches() {
    use no_mistakes_dynamodb_engine::key_condition::{check_key_condition, referenced_attributes};
    use std::collections::BTreeMap;

    let mut names = BTreeMap::new();
    names.insert("#pk".into(), "pk".into());
    names.insert("#sk".into(), "sk".into());

    for bad_kce in [
        "",
        "pk = :a AND sk > :b AND c = :c",
        "not an expression",
        "pk = :a AND pk = :b",
        "pk > :a",
        "pk = :a AND other = :b",
        "sk = :b",
        "sk = :a AND sk = :b",
    ] {
        assert!(
            !check_key_condition(bad_kce, &names, "pk", Some("sk")).valid,
            "{bad_kce}"
        );
    }
    assert!(!check_key_condition("pk = :a AND sk >= :b", &names, "pk", None).valid);
    for sk_kce in [
        "#pk = :a AND #sk BETWEEN :b AND :c",
        "#pk = :a AND begins_with(#sk, :p)",
        "#pk = :a AND #sk <= :b",
    ] {
        assert!(
            check_key_condition(sk_kce, &names, "pk", Some("sk")).has_sort_key_condition,
            "{sk_kce}"
        );
    }
    assert!(referenced_attributes("#pk = :a AND #sk < :b", &names).contains("sk"));
    assert!(DynamoSchema::parse_str(Path::new("bad.json"), "{").is_err());

    for bad_yaml in [
        "languages: [python]",
        "maxBatchGetItems: 0",
        "maxBatchWriteItems: 0",
        "maxTransactItems: 0",
        "allowScans:\n  - reason: ' '\n",
        "allowScans:\n  - reason: admin\n",
        "tenantKey:\n  attribute: ''\n",
        "ttl:\n  attribute: ''\n",
    ] {
        let bad: DynamodbAccessSafetyOptions = serde_yaml::from_str(bad_yaml).unwrap();
        assert!(bad.validate().is_err(), "{bad_yaml}");
    }
    assert!(!check_key_condition("éééééééééééé = :v", &names, "pk", Some("sk")).valid);
}

#[test]
fn devin_review_fixes_cover_initializers_branches_loops_modules_and_aliases() {
    let root = regressions_root();
    let schema_path = root.join("schema.json");
    let schema = DynamoSchema::parse_str(
        &schema_path,
        &std::fs::read_to_string(&schema_path).unwrap(),
    )
    .unwrap();
    let facts = load_facts(&root, &[]);
    let opts = DynamodbAccessSafetyOptions::default();
    let out = evaluate_facts("dynamodb-access-safety", &facts, Some(&schema), &opts).unwrap();

    let rs_findings = |target: &str| -> Vec<usize> {
        out.findings
            .iter()
            .filter(|f| f.file == "src/rust_devin_fixes.rs" && f.target.as_deref() == Some(target))
            .map(|f| f.line)
            .collect()
    };

    let scans = rs_findings("scan");
    assert!(
        scans.contains(&5)
            && scans.contains(&9)
            && scans.contains(&18)
            && scans.contains(&157)
            && scans.contains(&206),
        "expected init, diverge, if-let, module-alias, and multi-table scans: {scans:?}"
    );
    let rs_ops = &facts
        .iter()
        .find(|f| f.file == "src/rust_devin_fixes.rs")
        .unwrap()
        .operations;
    let op_at = |line: usize| rs_ops.iter().find(|op| op.line == line);
    assert_eq!(op_at(30).unwrap().limit, StaticValue::Unknown);
    assert_eq!(op_at(39).unwrap().limit, StaticValue::Known(10));
    assert_eq!(op_at(59).unwrap().limit, StaticValue::Known(10));
    assert!(
        op_at(65).is_none(),
        "mismatched branch replacement clears outer op"
    );

    // Discarded `let _ = if branch { batch.send() }` fires; tail return in `if_else_batch_tail_return` does not.
    let discarded = rs_findings("discarded-unprocessed-items");
    assert_eq!(
        discarded,
        vec![53, 214],
        "expected discarded-unprocessed-items on discarded batch builder & discarded-if: {discarded:?}"
    );
    assert!(rs_findings("invalid-key-condition").is_empty());
    assert!(rs_findings("duplicate-transaction-target").is_empty());

    // Multi-table conditional scan is allowed only when all reachable tables are exempted.
    let mut allow_both = DynamodbAccessSafetyOptions {
        allow_scans: vec![
            DynamoScanAllowEntry {
                file: Some("src/rust_devin_fixes.rs".into()),
                glob: None,
                table: Some("orders".into()),
                reason: "allowed primary export scan".into(),
            },
            DynamoScanAllowEntry {
                file: Some("src/rust_devin_fixes.rs".into()),
                glob: None,
                table: Some("archived_orders".into()),
                reason: "allowed archive export scan".into(),
            },
        ],
        ..Default::default()
    };
    let out_allowed =
        evaluate_facts("dynamodb-access-safety", &facts, Some(&schema), &allow_both).unwrap();
    assert!(
        !out_allowed
            .findings
            .iter()
            .any(|f| f.file == "src/rust_devin_fixes.rs"
                && f.line == 206
                && f.target.as_deref() == Some("scan")),
        "expected conditional scan on allowed tables to be exempted"
    );
    allow_both.allow_scans.pop();
    let out_partial =
        evaluate_facts("dynamodb-access-safety", &facts, Some(&schema), &allow_both).unwrap();
    assert!(
        out_partial
            .findings
            .iter()
            .any(|f| f.file == "src/rust_devin_fixes.rs"
                && f.line == 206
                && f.target.as_deref() == Some("scan")),
        "expected conditional scan with one unexempted table to still emit scan"
    );

    // Bug #2 & Bug #5 & Round 2 TS regressions: inspect extracted operations & findings directly.
    let ts_ops = &facts
        .iter()
        .find(|f| f.file == "src/ts_devin_fixes.ts")
        .unwrap()
        .operations;
    assert_eq!(ts_ops.len(), 11, "expected 11 TS ops: {ts_ops:#?}");
    // Outer reassigned table becomes Unknown; shadowed `const` restores Known("orders").
    assert_eq!(ts_ops[0].table, StaticValue::Unknown);
    assert_eq!(ts_ops[1].table, StaticValue::Known("orders".to_owned()));
    // for-of and for-in bindings become Dynamic -> index_name_specified = true & Unknown.
    assert!(ts_ops[2].index_name_specified);
    assert_eq!(ts_ops[2].index_name, StaticValue::Unknown);
    assert!(ts_ops[3].index_name_specified);
    assert_eq!(ts_ops[3].index_name, StaticValue::Unknown);
    // Outer `const outer` preserved after loop; outer `let assigned` invalidated by `for (assigned of keys)`.
    assert_eq!(ts_ops[4].table, StaticValue::Known("orders".to_owned()));
    assert_eq!(ts_ops[5].table, StaticValue::Unknown);
    // Paginator loop shadowing `const cmd` leaves outer `cmd` scan intact after loop.
    assert_eq!(ts_ops[8].operation, DynamoOpKind::Scan);
    assert_eq!(ts_ops[8].table, StaticValue::Known("orders".to_owned()));
    // Else branch keeps `table = Known("orders")` and emits gsi-strong-read; joined post-if is Unknown.
    assert_eq!(ts_ops[9].table, StaticValue::Known("orders".to_owned()));
    assert!(out.findings.iter().any(|f| {
        f.file == "src/ts_devin_fixes.ts" && f.target.as_deref() == Some("gsi-strong-read")
    }));
    assert_eq!(ts_ops[10].table, StaticValue::Unknown);
}

#[test]
fn outer_loop_and_spread_preserve_only_proven_evidence() {
    use no_mistakes_dynamodb_engine::facts::{
        DynamoBatchUnprocessedState::{HandledOnlyUnprocessed, Unknown},
        DynamoPaginationState::{
            BoundedLoop, ContinuationTokenDropped, SinglePageExplicit, UnboundedPaginator,
        },
    };
    let root = regressions_root().with_file_name("followups");
    let facts = load_facts(&root, &[]);
    let ops = &facts
        .iter()
        .find(|file| file.file == "src/outer.ts")
        .unwrap()
        .operations;
    assert_eq!(ops.len(), 7);
    assert_eq!(ops[0].pagination, SinglePageExplicit);
    assert_eq!(ops[1].pagination, ContinuationTokenDropped);
    assert_eq!(ops[2].unprocessed, Unknown);
    assert_eq!(ops[3].unprocessed, HandledOnlyUnprocessed);
    assert_eq!(ops[4].pagination, UnboundedPaginator);
    assert_eq!(ops[5].pagination, BoundedLoop);
    assert_eq!(ops[6].pagination, UnboundedPaginator);
}

#[test]
fn cursor_mutations_and_distinct_block_queues() {
    use no_mistakes_dynamodb_engine::facts::{
        DynamoBatchUnprocessedState::HandledOnlyUnprocessed,
        DynamoPaginationState::{BoundedLoop, ContinuationTokenDropped},
    };
    let root = regressions_root().with_file_name("followups");
    let facts = load_facts(&root, &[]);
    let ops = &facts
        .iter()
        .find(|file| file.file == "src/mutations.ts")
        .unwrap()
        .operations;
    assert_eq!(ops.len(), 6);
    assert_eq!(ops[0].pagination, ContinuationTokenDropped);
    assert_eq!(ops[1].pagination, ContinuationTokenDropped);
    assert_eq!(ops[2].pagination, BoundedLoop);
    assert_eq!(ops[3].unprocessed, HandledOnlyUnprocessed);
    assert_eq!(ops[4].unprocessed, HandledOnlyUnprocessed);
    assert_eq!(
        ops[5].unprocessed,
        no_mistakes_dynamodb_engine::facts::DynamoBatchUnprocessedState::Unknown
    );
}

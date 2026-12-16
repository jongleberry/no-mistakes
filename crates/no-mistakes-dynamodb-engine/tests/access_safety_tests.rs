use no_mistakes_dynamodb_engine::evaluate::{
    evaluate_facts, DynamoWarningPolicy, DynamodbAccessSafetyOptions,
};
use no_mistakes_dynamodb_engine::extract_file_facts;
use no_mistakes_dynamodb_engine::facts::DynamoFileFacts;
use no_mistakes_dynamodb_engine::schema::DynamoSchema;
use std::path::{Path, PathBuf};

fn fixture_dir(sub: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture")
        .join(sub)
}

fn load_facts_in(root: &Path, wrappers: &[String]) -> Vec<DynamoFileFacts> {
    fn visit_dir(dir: &Path, root: &Path, wrappers: &[String], out: &mut Vec<DynamoFileFacts>) {
        let mut entries: Vec<_> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        entries.sort();
        for path in entries {
            if path.is_dir() {
                visit_dir(&path, root, wrappers, out);
            } else {
                let rel = path
                    .strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                let source = std::fs::read_to_string(&path).unwrap();
                out.extend(extract_file_facts(&path, &rel, &source, wrappers));
            }
        }
    }
    let mut out = Vec::new();
    visit_dir(&root.join("src"), root, wrappers, &mut out);
    out
}

fn load_schema(root: &Path) -> DynamoSchema {
    let path = root.join("schema.json");
    let raw = std::fs::read_to_string(&path).unwrap();
    DynamoSchema::parse_str(&path, &raw).unwrap()
}

fn run_eval(
    sub: &str,
    warnings: DynamoWarningPolicy,
    wrappers: &[String],
) -> (Vec<String>, Vec<String>) {
    let root = fixture_dir(sub);
    let schema = load_schema(&root);
    let facts = load_facts_in(&root, wrappers);
    let opts = DynamodbAccessSafetyOptions {
        warnings,
        custom_wrappers: wrappers.to_vec(),
        allow_scans: serde_yaml::from_str(
            "- glob: src/admin/**\n  table: orders\n  reason: admin\n- file: src/admin.rs\n  table: orders\n  reason: admin\n",
        )
        .unwrap(),
        tenant_key: serde_yaml::from_str(
            "attribute: tenantId\nrequiredPrefix: TENANT#\ntables:\n  - orders\n",
        )
        .unwrap(),
        ttl: serde_yaml::from_str("attribute: expiresAt\ntables:\n  - sessions\n").unwrap(),
        ..Default::default()
    };
    let evaluated = evaluate_facts("dynamodb-access-safety", &facts, Some(&schema), &opts).unwrap();
    let collect_targets =
        |list: Vec<no_mistakes_rule_kernel::finding::RuleFinding>| -> Vec<String> {
            list.into_iter().filter_map(|f| f.target).collect()
        };
    (
        collect_targets(evaluated.findings),
        collect_targets(evaluated.advisories),
    )
}

#[test]
fn ts_fail_fixture_detects_all_blocking_and_advisory_targets() {
    let (findings, advisories) = run_eval(
        "ts-fail",
        DynamoWarningPolicy::Advise,
        &["dynamoHelper.exec".into()],
    );
    for expected in [
        "scan",
        "unbounded-paginator",
        "gsi-strong-read",
        "invalid-index",
        "invalid-key-condition",
        "dropped-continuation-token",
        "oversized-batch",
        "discarded-unprocessed-items",
        "duplicate-transaction-target",
        "unbounded-retry-loop",
        "missing-tenant-key",
        "missing-ttl",
    ] {
        assert!(
            findings.iter().any(|t| t == expected),
            "missing blocking target `{expected}` in {findings:?}"
        );
    }
    for adv in [
        "post-read-filtering",
        "per-row-read",
        "immediate-retry",
        "potential-hot-key",
    ] {
        assert!(
            advisories.iter().any(|t| t == adv),
            "missing advisory target `{adv}` in {advisories:?}"
        );
    }
}

#[test]
fn warnings_report_and_ignore_policies_are_honored() {
    let (report_findings, report_adv) = run_eval(
        "ts-fail",
        DynamoWarningPolicy::Report,
        &["dynamoHelper.exec".into()],
    );
    assert!(
        report_adv.is_empty(),
        "expected no advisories: {report_adv:?}"
    );
    assert!(report_findings.iter().any(|t| t == "per-row-read"));

    let (ignore_findings, ignore_adv) = run_eval(
        "ts-fail",
        DynamoWarningPolicy::Ignore,
        &["dynamoHelper.exec".into()],
    );
    assert!(ignore_adv.is_empty());
    assert!(!ignore_findings.iter().any(|t| t == "per-row-read"));
    assert!(!ignore_findings.iter().any(|t| t == "post-read-filtering"));
    assert!(!ignore_findings.iter().any(|t| t == "immediate-retry"));
}

#[test]
fn ts_pass_and_rust_pass_fixtures_are_clean() {
    let (ts_f, ts_a) = run_eval("ts-pass", DynamoWarningPolicy::Advise, &[]);
    assert!(ts_f.is_empty(), "unexpected ts-pass findings: {ts_f:?}");
    assert!(ts_a.is_empty(), "unexpected ts-pass advisories: {ts_a:?}");

    let (rs_f, rs_a) = run_eval("rust-pass", DynamoWarningPolicy::Advise, &[]);
    assert!(rs_f.is_empty(), "unexpected rust-pass findings: {rs_f:?}");
    assert!(rs_a.is_empty(), "unexpected rust-pass advisories: {rs_a:?}");
}

#[test]
fn rust_fail_fixture_detects_blocking_and_advisory_targets() {
    let (findings, advisories) = run_eval("rust-fail", DynamoWarningPolicy::Advise, &[]);
    for expected in [
        "scan",
        "unbounded-paginator",
        "gsi-strong-read",
        "invalid-index",
        "invalid-key-condition",
        "dropped-continuation-token",
        "discarded-unprocessed-items",
        "duplicate-transaction-target",
        "missing-tenant-key",
        "missing-ttl",
    ] {
        assert!(
            findings.iter().any(|t| t == expected),
            "missing rust blocking target `{expected}` in {findings:?}"
        );
    }
    for adv in ["post-read-filtering", "per-row-read", "potential-hot-key"] {
        assert!(
            advisories.iter().any(|t| t == adv),
            "missing rust advisory target `{adv}` in {advisories:?}"
        );
    }
}

#[test]
fn coverage_extra_fixture_exercises_doc_client_rust_batch_and_parse_errors() {
    let root = fixture_dir("coverage-extra");
    let yaml_schema = root.join("schema.yml");
    let raw_schema = std::fs::read_to_string(&yaml_schema).unwrap();
    let schema = DynamoSchema::parse_str(&yaml_schema, &raw_schema).unwrap();
    assert!(schema.tables.contains_key("orders"));

    let rels = [
        "src/doc_client.ts",
        "src/bad_parse.ts",
        "src/batch_extra.rs",
        "src/bad_parse.rs",
    ];
    let raw_files: Vec<_> = rels
        .iter()
        .map(|rel| {
            let path = root.join(rel);
            let src = std::fs::read_to_string(&path).unwrap();
            (path, *rel, src)
        })
        .collect();
    let inputs: Vec<_> = raw_files
        .iter()
        .map(|(p, r, s)| (p.as_path(), *r, s.as_str()))
        .collect();
    let loaded = no_mistakes_dynamodb_engine::extract_loaded_files_facts(&inputs, &[]);
    assert_eq!(loaded.len(), 4);
    for bad in ["src/bad_parse.ts", "src/bad_parse.rs"] {
        assert!(loaded
            .iter()
            .any(|f| f.file == bad && f.parse_error.is_some()));
    }

    let doc_facts = loaded
        .iter()
        .find(|f| f.file == "src/doc_client.ts")
        .unwrap();
    assert!(doc_facts.operations.len() >= 12, "{doc_facts:#?}");

    let rs_facts = loaded
        .iter()
        .find(|f| f.file == "src/batch_extra.rs")
        .unwrap();
    assert!(rs_facts.operations.len() >= 6, "{rs_facts:#?}");

    let opts = DynamodbAccessSafetyOptions {
        languages: vec!["rust".into()],
        tenant_key: serde_yaml::from_str(
            "attribute: tenantId\nrequiredPrefix: TENANT#\ntables:\n  - orders\nexcludeTables:\n  - ignored_tbl\n",
        )
        .unwrap(),
        ..Default::default()
    };
    let out = evaluate_facts("dynamodb-access-safety", &loaded, Some(&schema), &opts).unwrap();
    assert!(out.findings.iter().all(|f| f.file.ends_with(".rs")));

    let prefix_bad_opts = DynamodbAccessSafetyOptions {
        tenant_key: serde_yaml::from_str(
            "attribute: tenantId\nrequiredPrefix: ORG#\ntables:\n  - orders\n",
        )
        .unwrap(),
        ..Default::default()
    };
    let ts_root = fixture_dir("ts-fail");
    let ts_facts = load_facts_in(&ts_root, &[]);
    let ts_out = evaluate_facts(
        "dynamodb-access-safety",
        &ts_facts,
        Some(&schema),
        &prefix_bad_opts,
    )
    .unwrap();
    assert!(ts_out
        .findings
        .iter()
        .any(|f| f.target.as_deref() == Some("missing-tenant-key")));

    let tight_tx_opts = DynamodbAccessSafetyOptions {
        max_transact_items: 1,
        ..Default::default()
    };
    let mut tx_fact = rs_facts
        .operations
        .iter()
        .find(|op| {
            op.operation == no_mistakes_dynamodb_engine::facts::DynamoOpKind::TransactWriteItems
        })
        .unwrap()
        .clone();
    tx_fact.retry = no_mistakes_dynamodb_engine::facts::DynamoRetryState::UnboundedLoop;
    let tight_file = no_mistakes_dynamodb_engine::facts::DynamoFileFacts {
        file: "src/batch_extra.rs".into(),
        language: no_mistakes_dynamodb_engine::facts::DynamoLanguage::Rust,
        operations: vec![tx_fact],
        parse_error: None,
    };
    let tight_out = evaluate_facts(
        "dynamodb-access-safety",
        &[tight_file],
        Some(&schema),
        &tight_tx_opts,
    )
    .unwrap();
    for expected in ["oversized-batch", "unbounded-retry-loop"] {
        assert!(tight_out
            .findings
            .iter()
            .any(|f| f.target.as_deref() == Some(expected)));
    }
}

#[test]
fn wrapper_direct_return_named_paginators_and_tenant_prefix_regressions() {
    let ts_root = fixture_dir("ts-fail");
    let ts_facts = load_facts_in(&ts_root, &["dynamoHelper.exec".into()]);
    let ts_schema = load_schema(&ts_root);
    let ts_opts = DynamodbAccessSafetyOptions {
        warnings: DynamoWarningPolicy::Advise,
        custom_wrappers: vec!["dynamoHelper.exec".into()],
        tenant_key: serde_yaml::from_str(
            "attribute: tenantId\nrequiredPrefix: TENANT#\ntables:\n  - orders\n",
        )
        .unwrap(),
        ttl: serde_yaml::from_str("attribute: expiresAt\ntables:\n  - sessions\n").unwrap(),
        ..Default::default()
    };
    let ts_eval = evaluate_facts(
        "dynamodb-access-safety",
        &ts_facts,
        Some(&ts_schema),
        &ts_opts,
    )
    .unwrap();
    assert!(ts_eval.findings.iter().any(|f| {
        f.file == "src/bad-reads.ts" && f.line == 18 && f.target.as_deref() == Some("scan")
    }));
    assert!(!ts_eval.findings.iter().any(|f| {
        f.file == "src/bad-writes.ts"
            && f.line == 12
            && f.target.as_deref() == Some("discarded-unprocessed-items")
    }));

    let extra_root = fixture_dir("coverage-extra");
    let extra_facts = load_facts_in(&extra_root, &["myDynamoWrapper".into()]);
    let extra_schema = DynamoSchema::parse_str(
        &extra_root.join("schema.yml"),
        &std::fs::read_to_string(extra_root.join("schema.yml")).unwrap(),
    )
    .unwrap();
    let extra_opts = DynamodbAccessSafetyOptions {
        warnings: DynamoWarningPolicy::Ignore,
        custom_wrappers: vec!["myDynamoWrapper".into()],
        allow_scans: serde_yaml::from_str(
            "- file: src/devin_regressions.ts\n  table: orders\n  reason: allowed\n",
        )
        .unwrap(),
        tenant_key: serde_yaml::from_str(
            "attribute: tenantId\nrequiredPrefix: TENANT#\ntables:\n  - orders\n  - tenant_records\n  - unlisted_table\n",
        )
        .unwrap(),
        ttl: serde_yaml::from_str("attribute: expiresAt\ntables: [sessions]").unwrap(),
        ..Default::default()
    };
    let extra_eval = evaluate_facts(
        "dynamodb-access-safety",
        &extra_facts,
        Some(&extra_schema),
        &extra_opts,
    )
    .unwrap();
    let has = |file: &str, target: &str| {
        extra_eval
            .findings
            .iter()
            .any(|f| f.file == file && f.target.as_deref() == Some(target))
    };
    assert!(has(
        "src/devin_regressions.ts",
        "discarded-unprocessed-items"
    ));
    assert!(has("src/devin_regressions.ts", "unbounded-paginator"));
    assert!(has(
        "src/devin_regressions.ts",
        "dropped-continuation-token"
    ));
    assert_eq!(
        extra_facts
            .iter()
            .filter(|f| f.file == "src/devin_regressions.ts")
            .flat_map(|f| &f.operations)
            .filter(
                |op| op.operation == no_mistakes_dynamodb_engine::facts::DynamoOpKind::PaginateScan
            )
            .count(),
        1
    );
    assert!(!has("src/devin_regressions.ts", "scan"));
    assert!(has("src/devin_regressions.rs", "scan"));
    assert!(!has("src/devin_regressions.rs", "missing-ttl"));
    let has_msg = |file: &str, target: &str, needle: &str| {
        extra_eval.findings.iter().any(|f| {
            f.file == file && f.target.as_deref() == Some(target) && f.message.contains(needle)
        })
    };
    assert!(!has("src/devin_regressions.rs", "missing-tenant-key"));
    for expected in ["unlisted_table", "tenant_records", "WRONG#2"] {
        assert!(has_msg(
            "src/devin_regressions.ts",
            "missing-tenant-key",
            expected
        ));
    }
    assert!(!has_msg(
        "src/devin_regressions.ts",
        "missing-tenant-key",
        "on table `orders` omits required tenant key attribute"
    ));
    assert_eq!(
        extra_eval
            .findings
            .iter()
            .filter(|f| f.file == "src/devin_regressions.rs"
                && f.target.as_deref() == Some("unbounded-paginator"))
            .count(),
        1
    );
    assert!(!extra_eval.findings.iter().any(|f| {
        f.file == "src/devin_regressions.rs"
            && f.line <= 20
            && f.target.as_deref() == Some("discarded-unprocessed-items")
    }));
    assert!(has(
        "src/devin_regressions.rs",
        "discarded-unprocessed-items"
    ));
    assert!(!extra_eval
        .findings
        .iter()
        .any(|f| f.file == "src/devin_regressions.ts"
            && f.line <= 17
            && f.target.as_deref() == Some("discarded-unprocessed-items")));
    let tight = evaluate_facts(
        "dynamodb-access-safety",
        &extra_facts,
        Some(&extra_schema),
        &DynamodbAccessSafetyOptions {
            warnings: DynamoWarningPolicy::Ignore,
            max_batch_write_items: 2,
            max_transact_items: 1,
            ..Default::default()
        },
    )
    .unwrap();
    let oversized: Vec<_> = tight
        .findings
        .iter()
        .filter(|f| {
            f.file == "src/devin_regressions.rs" && f.target.as_deref() == Some("oversized-batch")
        })
        .collect();
    assert_eq!(oversized.len(), 3);
    assert!(oversized
        .iter()
        .any(|f| f.message.contains("at least 3 items")));
}

#[test]
fn loop_evidence_belongs_to_one_send_and_its_innermost_loop() {
    use no_mistakes_dynamodb_engine::facts::{
        DynamoBatchUnprocessedState as Batch, DynamoPaginationState as Page,
        DynamoRetryState as Retry,
    };

    let files = load_facts_in(&fixture_dir("loop-scope"), &[]);
    let operations = |path: &str| &files.iter().find(|f| f.file == path).unwrap().operations;
    let keys = operations("src/keys.ts");
    assert_eq!(
        keys.iter().map(|f| f.in_loop).collect::<Vec<_>>(),
        [true, true, false]
    );
    assert!(keys.iter().all(|f| f.retry == Retry::None));
    let ts = operations("src/loops.ts");
    assert_eq!(ts[1].pagination, Page::BoundedLoop);
    assert_eq!(ts[6].unprocessed, Batch::RetriedFullBatch);
    let rust = operations("src/lib.rs");
    assert_eq!(ts[9].pagination, Page::UnboundedPaginator);
    for pair in ts[10..14].as_chunks::<2>().0 {
        assert_eq!(pair[0].pagination, Page::ContinuationTokenDropped);
        assert_eq!(pair[1].pagination, Page::ContinuationTokenHandled);
    }
    assert_eq!(ts[14].unprocessed, Batch::Unknown);
    assert_eq!(rust[9].pagination, Page::UnboundedPaginator);
    assert_eq!(rust[10].pagination, Page::BoundedLoop);
    assert_eq!(rust[11].pagination, Page::UnboundedPaginator);
    assert_eq!(rust[12].unprocessed, Batch::RetriedFullBatch);
    assert_eq!(rust[13].unprocessed, Batch::Unknown);
    assert_eq!(rust[14].unprocessed, Batch::Unknown);
    assert_eq!(rust[15].pagination, Page::BoundedLoop);
    assert_eq!(rust[16].pagination, Page::SinglePageExplicit);
    assert_eq!(ts[15].retry, Retry::UnboundedLoop);
    assert_eq!(ts[16].pagination, Page::SinglePageExplicit);
    assert_eq!(rust[17].pagination, Page::UnboundedPaginator);
    assert_eq!(rust[18].unprocessed, Batch::Unknown);
    assert!(ts[17..19]
        .iter()
        .all(|op| op.pagination == Page::UnboundedPaginator));
    assert_eq!(rust[5].retry, Retry::BoundedWithBackoff);
    assert_eq!(rust[6].pagination, Page::BoundedLoop);
    for (ops, offset) in [(ts, 2), (rust, 1)] {
        assert_eq!(ops[8].unprocessed, Batch::Discarded);
        assert_eq!(ops[0].pagination, Page::UnboundedPaginator);
        assert_eq!(ops[offset].pagination, Page::ContinuationTokenHandled);
        assert_eq!(ops[offset + 1].pagination, Page::ContinuationTokenDropped);
        assert_eq!(ops[offset + 2].unprocessed, Batch::HandledOnlyUnprocessed);
        assert_eq!(ops[offset + 2].retry, Retry::UnboundedLoop);
        assert_eq!(ops[offset + 3].retry, Retry::BoundedWithBackoff);
    }
}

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
    let mut out = Vec::new();
    let src_dir = root.join("src");
    collect_dir(&src_dir, root, wrappers, &mut out);
    out
}

fn collect_dir(dir: &Path, root: &Path, wrappers: &[String], out: &mut Vec<DynamoFileFacts>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            collect_dir(&path, root, wrappers, out);
        } else {
            let rel = path
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            let source = std::fs::read_to_string(&path).unwrap();
            if let Some(f) = extract_file_facts(&path, &rel, &source, wrappers) {
                out.push(f);
            }
        }
    }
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
    let findings = evaluated
        .findings
        .into_iter()
        .filter_map(|f| f.target)
        .collect();
    let advisories = evaluated
        .advisories
        .into_iter()
        .filter_map(|f| f.target)
        .collect();
    (findings, advisories)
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

    let ts_path = root.join("src/doc_client.ts");
    let ts_bad = root.join("src/bad_parse.ts");
    let rs_path = root.join("src/batch_extra.rs");
    let rs_bad = root.join("src/bad_parse.rs");
    let ts_src = std::fs::read_to_string(&ts_path).unwrap();
    let ts_bad_src = std::fs::read_to_string(&ts_bad).unwrap();
    let rs_src = std::fs::read_to_string(&rs_path).unwrap();
    let rs_bad_src = std::fs::read_to_string(&rs_bad).unwrap();

    let loaded = no_mistakes_dynamodb_engine::extract_loaded_files_facts(
        &[
            (&ts_path, "src/doc_client.ts", &ts_src),
            (&ts_bad, "src/bad_parse.ts", &ts_bad_src),
            (&rs_path, "src/batch_extra.rs", &rs_src),
            (&rs_bad, "src/bad_parse.rs", &rs_bad_src),
        ],
        &[],
    );
    assert_eq!(loaded.len(), 4);
    assert!(loaded
        .iter()
        .any(|f| f.file == "src/bad_parse.ts" && f.parse_error.is_some()));
    assert!(loaded
        .iter()
        .any(|f| f.file == "src/bad_parse.rs" && f.parse_error.is_some()));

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
    assert!(tight_out
        .findings
        .iter()
        .any(|f| f.target.as_deref() == Some("oversized-batch")));
    assert!(tight_out
        .findings
        .iter()
        .any(|f| f.target.as_deref() == Some("unbounded-retry-loop")));
}

#[test]
fn key_condition_and_options_validation_cover_edge_branches() {
    use no_mistakes_dynamodb_engine::key_condition::{check_key_condition, referenced_attributes};
    use std::collections::BTreeMap;

    let mut names = BTreeMap::new();
    names.insert("#pk".into(), "pk".into());
    names.insert("#sk".into(), "sk".into());

    assert!(!check_key_condition("", &names, "pk", Some("sk")).valid);
    assert!(!check_key_condition("pk = :a AND sk > :b AND c = :c", &names, "pk", Some("sk")).valid);
    assert!(!check_key_condition("not an expression", &names, "pk", Some("sk")).valid);
    assert!(!check_key_condition("pk = :a AND pk = :b", &names, "pk", Some("sk")).valid);
    assert!(!check_key_condition("pk > :a", &names, "pk", Some("sk")).valid);
    assert!(!check_key_condition("pk = :a AND other = :b", &names, "pk", Some("sk")).valid);
    assert!(!check_key_condition("pk = :a AND sk >= :b", &names, "pk", None).valid);
    assert!(!check_key_condition("sk = :b", &names, "pk", Some("sk")).valid);
    assert!(!check_key_condition("sk = :a AND sk = :b", &names, "pk", Some("sk")).valid);
    assert!(
        check_key_condition(
            "#pk = :a AND #sk BETWEEN :b AND :c",
            &names,
            "pk",
            Some("sk")
        )
        .has_sort_key_condition
    );
    assert!(
        check_key_condition(
            "#pk = :a AND begins_with(#sk, :p)",
            &names,
            "pk",
            Some("sk")
        )
        .has_sort_key_condition
    );
    assert!(
        check_key_condition("#pk = :a AND #sk <= :b", &names, "pk", Some("sk"))
            .has_sort_key_condition
    );
    assert!(referenced_attributes("#pk = :a AND #sk < :b", &names).contains("sk"));

    assert!(DynamoSchema::parse_str(Path::new("bad.json"), "{").is_err());

    let bad_lang: DynamodbAccessSafetyOptions =
        serde_yaml::from_str("languages: [python]").unwrap();
    assert!(bad_lang.validate().is_err());
    let bad_get: DynamodbAccessSafetyOptions = serde_yaml::from_str("maxBatchGetItems: 0").unwrap();
    assert!(bad_get.validate().is_err());
    let bad_write: DynamodbAccessSafetyOptions =
        serde_yaml::from_str("maxBatchWriteItems: 0").unwrap();
    assert!(bad_write.validate().is_err());
    let bad_tx: DynamodbAccessSafetyOptions = serde_yaml::from_str("maxTransactItems: 0").unwrap();
    assert!(bad_tx.validate().is_err());
    let bad_allow: DynamodbAccessSafetyOptions =
        serde_yaml::from_str("allowScans:\n  - reason: ' '\n").unwrap();
    assert!(bad_allow.validate().is_err());
    let unscoped_allow: DynamodbAccessSafetyOptions =
        serde_yaml::from_str("allowScans:\n  - reason: admin\n").unwrap();
    assert!(unscoped_allow.validate().is_err());
    let bad_tk: DynamodbAccessSafetyOptions =
        serde_yaml::from_str("tenantKey:\n  attribute: ''\n").unwrap();
    assert!(bad_tk.validate().is_err());
    let bad_ttl: DynamodbAccessSafetyOptions =
        serde_yaml::from_str("ttl:\n  attribute: ''\n").unwrap();
    assert!(bad_ttl.validate().is_err());

    // Multibyte UTF-8 at byte index 11 must never panic in strip_begins_with.
    assert!(!check_key_condition("éééééééééééé = :v", &names, "pk", Some("sk")).valid);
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
    assert!(extra_eval.findings.iter().any(|f| {
        f.file == "src/devin_regressions.ts"
            && f.target.as_deref() == Some("missing-tenant-key")
            && f.message.contains("unlisted_table")
    }));
    assert!(extra_eval.findings.iter().any(|f| {
        f.file == "src/devin_regressions.ts"
            && f.target.as_deref() == Some("missing-tenant-key")
            && f.message.contains("tenant_records")
    }));
    assert!(!extra_eval.findings.iter().any(|f| {
        f.file == "src/devin_regressions.ts"
            && f.target.as_deref() == Some("missing-tenant-key")
            && f.message.contains("omits required tenant key attribute")
            && f.message.contains("`orders`")
    }));
    assert!(extra_eval.findings.iter().any(|f| {
        f.file == "src/devin_regressions.ts"
            && f.target.as_deref() == Some("missing-tenant-key")
            && f.message.contains("WRONG#2")
    }));
    assert_eq!(
        extra_eval
            .findings
            .iter()
            .filter(|f| {
                f.file == "src/devin_regressions.rs"
                    && f.target.as_deref() == Some("unbounded-paginator")
            })
            .count(),
        1
    );
    assert!(!has(
        "src/devin_regressions.rs",
        "discarded-unprocessed-items"
    ));
    assert!(
        !extra_eval.findings.iter().any(|f| {
            f.file == "src/devin_regressions.ts"
                && f.line <= 17
                && f.target.as_deref() == Some("discarded-unprocessed-items")
        }),
        "direct batch return should not flag discarded-unprocessed-items"
    );
}

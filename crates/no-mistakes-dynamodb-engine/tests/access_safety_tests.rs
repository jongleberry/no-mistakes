use no_mistakes_dynamodb_engine::evaluate::{
    evaluate_facts, DynamoWarningPolicy, DynamodbAccessSafetyOptions,
};
use no_mistakes_dynamodb_engine::extract_file_facts;
use no_mistakes_dynamodb_engine::facts::DynamoFileFacts;
use no_mistakes_dynamodb_engine::schema::DynamoSchema;
use no_mistakes_dynamodb_engine::ts::ProviderLookup;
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
fn linear_delay_passes_but_the_final_subset_is_lost() {
    let (ts_f, ts_a) = run_eval("ts-pass", DynamoWarningPolicy::Advise, &[]);
    assert_eq!(ts_f, ["discarded-unprocessed-items"]);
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
        unresolved_send_lines: Vec::new(),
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

#[path = "support/loop_evidence.rs"]
mod loop_evidence;

#[test]
fn dynamodb_unresolved_sends_are_not_operations() {
    let root = fixture_dir("unresolved");
    let wrappers = vec!["gateway".to_owned()];
    for (name, unresolved, scans) in [
        ("review.ts", vec![], vec![4]),
        ("barrel.ts", vec![4, 5, 7], vec![]),
        ("factory.rs", vec![4, 9], vec![]),
        ("sends.rs", vec![4], vec![5, 12]),
        ("namespace.ts", vec![8, 9], vec![11]),
        ("sends.ts", vec![11, 12, 16, 17, 20], vec![13, 14, 15]),
    ] {
        let path = root.join(name);
        let source = std::fs::read_to_string(&path).unwrap();
        let facts = extract_file_facts(&path, name, &source, &wrappers).unwrap();
        assert!(facts.has_evidence());
        assert_eq!(facts.unresolved_send_lines, unresolved, "{name}");
        let actual: Vec<_> = facts
            .operations
            .iter()
            .filter(|op| op.operation == no_mistakes_dynamodb_engine::facts::DynamoOpKind::Scan)
            .map(|op| op.line)
            .collect();
        assert_eq!(actual, scans, "{name}");
    }
}

#[test]
fn dynamodb_factory_sends_require_sdk_evidence() {
    for (fixture, sender, provider, lines) in [
        ("unresolved", "combined.ts", "local.ts", vec![3]),
        ("helper-controls", "bus.ts", "messages.ts", vec![]),
    ] {
        let prepare = |name: &str| {
            let path = fixture_dir(fixture).join(name);
            let source = std::fs::read_to_string(&path).unwrap();
            no_mistakes_ts_facts::ast::with_program(&path, &source, |program, src| {
                no_mistakes_dynamodb_engine::ts::extract_ts_program_facts(name, program, src, &[])
            })
            .unwrap()
        };
        let producer = prepare(provider);
        let facts = prepare(sender).project(|_| Some(ProviderLookup::Prepared(&producer)));
        assert_eq!(facts.unresolved_send_lines, lines);
        assert!(facts.operations.is_empty());
    }
}

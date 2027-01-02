use no_mistakes_core::check_ratchet::advisories;
use no_mistakes_core::codebase::rules::RuleFinding;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_register_postgres::CheckFactMapPostgresExt as _;
use std::path::Path;

#[test]
fn native_advisory_fingerprint_includes_every_statement_digest() {
    use no_mistakes_core::config::v2::schema::{RuleDef, RuleScope, RuleSeverity};

    let root = Path::new("/repo");
    let config = NoMistakesConfig {
        baseline_ratchet: Some("baseline.json".into()),
        rules: vec![RuleDef {
            rule: "postgres-explicit-columns".into(),
            severity: RuleSeverity::Advisory,
            scope: Some(RuleScope::Repository),
            ..Default::default()
        }],
        ..Default::default()
    };
    let finding = RuleFinding {
        rule: "postgres-explicit-columns".into(),
        file: "db/query.sql".into(),
        line: 1,
        message: "db/query.sql:1: SELECT * reads all columns".into(),
        import: None,
        target: None,
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
    };
    let findings = [finding];
    let facts = {
        let mut __s = no_mistakes_core::codebase::check_facts::CheckFactMap::default();
        __s.baseline_sql_gaps = Some(Default::default());
        __s
    };
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(&[]);
    let render = |findings: &[RuleFinding]| {
        let mut sql =
            advisories::SqlFingerprints::for_rule_findings(root, &facts, &config, findings);
        advisories::sites(root, &sources, &facts, &config, findings, &[], &mut sql)
            .into_iter()
            .map(|site| site.fingerprint)
            .collect::<Vec<_>>()
    };
    let without_evidence = render(&findings);
    let finding = &findings[0];
    let key = (
        finding.rule.clone(),
        finding.file.clone(),
        finding.line,
        finding.message.clone(),
    );
    let sink = facts.baseline_sql_gaps.as_ref().unwrap();
    sink.native_findings
        .entry(key.clone())
        .or_default()
        .insert((1, 1), ("first".into(), "first-raw".into()));
    let with_one_statement = render(&findings);
    sink.native_findings
        .entry(key)
        .or_default()
        .insert((1, 2), ("second".into(), "second-raw".into()));
    let with_both_statements = render(&findings);

    assert_ne!(without_evidence, with_one_statement);
    assert_eq!(with_both_statements.len(), 2);
    assert_eq!(&with_both_statements[..1], &with_one_statement);
    assert_ne!(with_both_statements[0], with_both_statements[1]);
    let unrelated = RuleFinding {
        file: "db/other.sql".into(),
        ..finding.clone()
    };
    let with_unrelated = render(&[finding.clone(), finding.clone(), unrelated]);
    assert_eq!(&with_unrelated[..2], &with_both_statements);
    assert_eq!(with_unrelated.len(), 3);
}

#[test]
fn required_predicate_fallback_fingerprint_uses_column_metadata_not_prose() {
    let root = Path::new("/repo");
    let sql_path = no_mistakes_invocation::RepoPath::resolve_os_path(root, "db/query.sql");
    let sql = "SELECT * FROM orders;\n";
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(&[]);
    let mut prepared =
        no_mistakes_register_postgres::postgres::prepared::PreparedPostgresFacts::default();
    let tokens = no_mistakes_postgres_sql::parse::fingerprint_text::lex_native_with_prefix(sql);
    prepared.ratchet_native_files.insert(
        sql_path,
        no_mistakes_register_postgres::postgres::ratchet::native::prepare(sql, &tokens, false),
    );
    let facts = {
        let mut __s = no_mistakes_core::codebase::check_facts::CheckFactMap::default();
        let mut map =
            no_mistakes_register_postgres::postgres::check_analysis::map::PostgresMapFacts::default(
            );
        map.prepared = prepared;
        __s.postgres_payload = map.into_payload();
        __s
    };
    let req_a = RuleFinding {
        rule: "postgres-required-predicates".to_string(),
        file: "db/query.sql".to_string(),
        line: 1,
        message: "db/query.sql:1: SELECT on orders does not constrain required column tenant_id"
            .to_string(),
        import: Some("orders:tenant_id".to_string()),
        target: Some("orders".to_string()),
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
    };
    let req_b = RuleFinding {
        message: "db/query.sql:1: SELECT on orders does not constrain required column account_id"
            .to_string(),
        import: Some("orders:account_id".to_string()),
        ..req_a.clone()
    };
    let req_a_reworded = RuleFinding {
        message: "db/query.sql:1: reworded required predicate prose".to_string(),
        ..req_a.clone()
    };
    let fp = |item: &RuleFinding| {
        advisories::sites(
            root,
            &sources,
            &facts,
            &NoMistakesConfig::default(),
            std::slice::from_ref(item),
            &[],
            &mut advisories::SqlFingerprints::default(),
        )[0]
        .fingerprint
        .clone()
    };
    assert_eq!(fp(&req_a), fp(&req_a_reworded));
    assert_ne!(fp(&req_a), fp(&req_b));
}

#[test]
fn table_shape_view_gaps_and_same_owner_subjects_stay_distinct() {
    let root = Path::new("/repo");
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(&[]);
    let mut facts = no_mistakes_core::codebase::check_facts::CheckFactMap::default();
    facts.enable_baseline_sql_gaps();
    let gap = |view: &str, text: &str| RuleFinding {
        rule: "postgres-table-shape".into(),
        file: "<postgres-schema>".into(),
        line: 1,
        message: text.into(),
        import: Some(format!("view:{view}")),
        target: None,
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
    };
    let fp = |item: &RuleFinding| {
        advisories::sites(
            root,
            &sources,
            &facts,
            &NoMistakesConfig::default(),
            std::slice::from_ref(item),
            &[],
            &mut advisories::SqlFingerprints::default(),
        )[0]
        .fingerprint
        .clone()
    };
    let v1 = gap(
        "public.\"first view: left\"",
        "write-only columns cannot be checked",
    );
    let v1_reworded = gap("public.\"first view: left\"", "different prose wording");
    let v2 = gap(
        "public.\"first view: right\"",
        "write-only columns cannot be checked",
    );
    assert_eq!(fp(&v1), fp(&v1_reworded));
    assert_ne!(fp(&v1), fp(&v2));

    let verdict = no_mistakes_register_postgres::postgres::SqlObligationVerdict {
        profile: Default::default(),
        rule: "postgres-sql-shape-policy".into(),
        application: None,
        subcheck: "vacuous-not-null-or".into(),
        file: "db/schema.sql".into(),
        span: (0, 10),
        status: no_mistakes_register_postgres::postgres::SqlVerdictStatus::Violation,
        advisory: true,
        evidence: None,
        known_prefix: None,
        helper_lines: Vec::new(),
        residual_reasons: vec!["r".into()],
    };
    let owner = (
        no_mistakes_invocation::RepoPath::resolve_os_path(root, "db/schema.sql"),
        (1, 1),
        None,
    );
    facts.record_baseline_advisory_owner(&verdict, owner.clone(), "subject-a".into(), None);
    facts.record_baseline_advisory_owner(&verdict, owner, "subject-b".into(), None);
    assert_eq!(facts.baseline_advisory_owners(&verdict).len(), 2);
}

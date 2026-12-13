use super::super::advisories;
use crate::codebase::rules::{RuleFinding, SuppressedFinding};
use crate::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::suppression::{SuppressionDirective, SuppressionDirectiveKind};
use std::path::Path;

#[test]
fn advisory_source_and_offset_helpers_handle_missing_and_invalid_inputs() {
    let finding = |rule: &str, target: Option<&str>| RuleFinding {
        rule: rule.to_string(),
        file: "src/a.ts".to_string(),
        line: 1,
        message: "msg".to_string(),
        import: None,
        target: target.map(str::to_string),
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
    };
    assert_eq!(
        advisories::offsets::index(&finding("other-rule", Some("offset"))),
        None
    );
    assert_eq!(
        advisories::offsets::index(&finding("postgres-no-offset", None)),
        None
    );
    assert_eq!(
        advisories::offsets::index(&finding("postgres-no-offset", Some("offset"))),
        Some(0)
    );
    assert_eq!(
        advisories::offsets::index(&finding("postgres-no-offset", Some("offset#2"))),
        Some(1)
    );
    assert_eq!(
        advisories::offsets::index(&finding("postgres-no-offset", Some("offset#0"))),
        None
    );
    assert_eq!(
        advisories::offsets::index(&finding("postgres-no-offset", Some("offset#bad"))),
        None
    );
    assert_eq!(
        advisories::source::without_line_directive("plain code"),
        "plain code"
    );
    assert_eq!(
        advisories::source::without_line_directive("foo // no-mistakes-disable-line rule"),
        "foo "
    );
    assert_eq!(
        advisories::source::without_line_directive("foo no-mistakes-disable-line rule"),
        "foo no-mistakes-disable-line rule"
    );
    let mut cache = std::collections::BTreeMap::new();
    let sources = crate::codebase::rules::source_store_for_files(&[]);
    assert_eq!(
        advisories::source::line_at(
            &mut cache,
            &sources,
            Path::new("/nonexistent"),
            ("missing.ts", 1, "queues-check"),
        ),
        ("", None)
    );
}

#[test]
fn suppressed_advisory_without_line_omits_line_and_ignores_first_line_source() {
    let root = no_mistakes_invocation::RepoPath::resolve_os_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../test-cases/check-baseline/low-const-init-initial",
    );
    let config = NoMistakesConfig::default();
    let facts = crate::codebase::check_facts::CheckFactMap::default();
    let sources = crate::codebase::rules::source_store_for_files(&[
        no_mistakes_invocation::RepoPath::resolve_os_path(&root, "src/queries.ts"),
    ]);
    let suppressed_none = SuppressedFinding {
        native_advisory: false,
        domain: "advisories".to_string(),
        rule: "dummy-rule".to_string(),
        file: "src/queries.ts".to_string(),
        line: None,
        reason: "src/queries.ts: file advisory".to_string(),
        source_file: "src/queries.ts".to_string(),
        directive: SuppressionDirective {
            kind: SuppressionDirectiveKind::File,
            line: 1,
        },
    };
    let suppressed_line_one = SuppressedFinding {
        native_advisory: false,
        line: Some(1),
        reason: "src/queries.ts:1: file advisory".to_string(),
        ..suppressed_none.clone()
    };
    let mut sql_fp = advisories::SqlFingerprints::default();
    let sites = advisories::sites(
        &root,
        &sources,
        &facts,
        &config,
        &[],
        &[suppressed_none, suppressed_line_one.clone()],
        &mut sql_fp,
    );
    assert_eq!(sites.len(), 2);
    assert_eq!(sites[0].line, None);
    assert_eq!(sites[1].line, Some(1));
    assert_eq!(
        sites[0].fingerprint,
        super::super::fingerprint(["file", "", "", ""])
    );
    assert_ne!(sites[0].fingerprint, sites[1].fingerprint);
    let reworded = SuppressedFinding {
        reason: "src/queries.ts: completely reworded diagnostic prose".to_string(),
        ..suppressed_line_one
    };
    let mut reworded_sql = advisories::SqlFingerprints::default();
    let reworded_sites = advisories::sites(
        &root,
        &sources,
        &facts,
        &config,
        &[],
        &[reworded],
        &mut reworded_sql,
    );
    assert_eq!(sites[1].fingerprint, reworded_sites[0].fingerprint);
    let serialized = serde_json::to_value(&sites[0]).unwrap();
    assert!(serialized.get("line").is_none(), "{serialized}");
}

#[test]
fn sql_fingerprints_take_falls_back_to_line_digest_when_absent_from_queue() {
    let root = Path::new("/repo");
    let sql_path = no_mistakes_invocation::RepoPath::resolve_os_path(root, "db/query.sql");
    let sql = "SELECT * FROM orders;\n";
    let sources = crate::codebase::rules::source_store_for_files(&[]);
    let mut prepared = crate::codebase::postgres::prepared::PreparedPostgresFacts::default();
    let tokens = no_mistakes_postgres_sql::parse::fingerprint_text::lex_native_with_prefix(sql);
    prepared.ratchet_native_files.insert(
        sql_path,
        crate::codebase::postgres::ratchet::native::prepare(sql, &tokens, false),
    );
    let facts = crate::codebase::check_facts::CheckFactMap {
        postgres_payload: crate::codebase::postgres::check_analysis::map::PostgresMapFacts {
            prepared,
            ..Default::default()
        }
        .into_payload(),
        ..Default::default()
    };
    let mut sql_fp = advisories::SqlFingerprints::default();
    let finding = RuleFinding {
        rule: "postgres-explicit-columns".to_string(),
        file: "db/query.sql".to_string(),
        line: 1,
        message: "db/query.sql:1: SELECT * reads all columns".to_string(),
        import: None,
        target: None,
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
    };
    let sites = advisories::sites(
        root,
        &sources,
        &facts,
        &NoMistakesConfig::default(),
        std::slice::from_ref(&finding),
        &[],
        &mut sql_fp,
    );
    assert_eq!(sites.len(), 1);
    assert_eq!(sites[0].line, Some(1));
    let reworded = RuleFinding {
        message: "db/query.sql:1: reworded SELECT * advisory prose".to_string(),
        ..finding
    };
    let reworded_sites = advisories::sites(
        root,
        &sources,
        &facts,
        &NoMistakesConfig::default(),
        &[reworded],
        &[],
        &mut advisories::SqlFingerprints::default(),
    );
    assert_eq!(sites[0].fingerprint, reworded_sites[0].fingerprint);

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

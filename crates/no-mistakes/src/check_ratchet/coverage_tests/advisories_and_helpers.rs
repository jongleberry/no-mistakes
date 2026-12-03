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
    assert_eq!(
        advisories::without_helper_lines("msg; helper lines [unclosed"),
        "msg; helper lines [unclosed"
    );
    assert_eq!(
        advisories::without_helper_lines("msg; helper lines [notdigits]"),
        "msg; helper lines [notdigits]"
    );
    let mut cache = std::collections::BTreeMap::new();
    let sources = crate::codebase::rules::source_store_for_files(&[]);
    assert_eq!(
        advisories::source::line_at(
            &mut cache,
            &sources,
            Path::new("/nonexistent"),
            "missing.ts",
            1,
        ),
        ("", None)
    );
}

#[test]
fn suppressed_advisory_without_line_omits_line_and_ignores_first_line_source() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check-baseline/low-const-init-initial");
    let config = NoMistakesConfig::default();
    let facts = crate::codebase::check_facts::CheckFactMap::default();
    let sources = crate::codebase::rules::source_store_for_files(&[root.join("src/queries.ts")]);
    let suppressed_none = SuppressedFinding {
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
        &[suppressed_none, suppressed_line_one],
        &mut sql_fp,
    );
    assert_eq!(sites.len(), 2);
    assert_eq!(sites[0].line, None);
    assert_eq!(sites[1].line, Some(1));
    assert_eq!(
        sites[0].fingerprint,
        super::super::fingerprint(["", "file advisory"])
    );
    assert_ne!(sites[0].fingerprint, sites[1].fingerprint);
    let serialized = serde_json::to_value(&sites[0]).unwrap();
    assert!(serialized.get("line").is_none(), "{serialized}");
}

#[test]
fn sql_fingerprints_take_falls_back_to_line_digest_when_absent_from_queue() {
    let root = Path::new("/repo");
    let sql_path = root.join("db/query.sql");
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
    };
    let sites = advisories::sites(
        root,
        &sources,
        &facts,
        &NoMistakesConfig::default(),
        &[finding],
        &[],
        &mut sql_fp,
    );
    assert_eq!(sites.len(), 1);
    assert_eq!(sites[0].line, Some(1));
}

#[test]
fn sql_fingerprints_for_rule_findings_handles_missing_gaps_missing_target_and_multi_digest() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check-baseline/low-const-init-initial");
    let config = crate::config::v2::load_v2_config(&root).unwrap();
    let offset_missing_target = RuleFinding {
        rule: "postgres-no-offset".to_string(),
        file: "src/queries.ts".to_string(),
        line: 3,
        message: "src/queries.ts:3: offset".to_string(),
        import: None,
        target: None,
        causes: Vec::new(),
    };
    let native_finding = RuleFinding {
        rule: "postgres-explicit-columns".to_string(),
        file: "db/query.sql".to_string(),
        line: 2,
        message: "db/query.sql:2: SELECT *".to_string(),
        import: None,
        target: None,
        causes: Vec::new(),
    };
    let missing_gaps = advisories::SqlFingerprints::for_rule_findings(
        &root,
        &CheckFactMap::default(),
        &config,
        &[native_finding.clone()],
    );
    assert!(missing_gaps.by_finding.is_empty());

    let sink = crate::codebase::postgres_analysis::SqlGapSink::default();
    sink.record_native_finding(&native_finding, "digest-a".to_string());
    sink.record_native_finding(&native_finding, "digest-b".to_string());
    let mut with_multi_digest = CheckFactMap::default();
    with_multi_digest.baseline_sql_gaps = Some(sink);
    let saved = advisories::SqlFingerprints::for_rule_findings(
        &root,
        &with_multi_digest,
        &config,
        &[offset_missing_target, native_finding],
    );
    assert_eq!(saved.by_finding.len(), 1);
}

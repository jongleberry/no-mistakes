use no_mistakes_core::check_ratchet::advisories;
use no_mistakes_core::codebase::rules::{RuleFinding, SuppressedFinding};
use no_mistakes_core::config::v2::NoMistakesConfig;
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
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(&[]);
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
    let facts = no_mistakes_core::codebase::check_facts::CheckFactMap::default();
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(&[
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
        no_mistakes_core::check_ratchet::fingerprint(["file", "", "", ""])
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
}

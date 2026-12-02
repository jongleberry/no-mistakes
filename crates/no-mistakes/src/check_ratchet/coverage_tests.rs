use super::{profile_id, BaselineCoverage, BaselineEntry};
use crate::codebase::check_facts::CheckFactPlan;
use crate::codebase::postgres_analysis::identifier_plan::SqlIdentifierScan;
use crate::codebase::postgres_analysis::options::EmbeddedSqlOptions;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use std::collections::BTreeSet;
use std::path::Path;

#[test]
fn coverage_checks_incomplete_low_profiles_and_generic_kinds() {
    let root = Path::new("/repo");
    let rule: RuleDef =
        serde_yaml::from_str("rule: postgres-no-offset\nscope: repository\n").unwrap();
    let config = NoMistakesConfig {
        rules: vec![rule],
        ..Default::default()
    };
    let profile = EmbeddedSqlOptions {
        import_specifier: "@example/db".to_string(),
        executor_names: vec!["execute".to_string()],
        ..Default::default()
    };
    let mut plan = CheckFactPlan::default();
    plan.sql_identifier_profiles.insert(
        profile.clone(),
        vec![SqlIdentifierScan::new(
            root,
            &config,
            &config.rules[0],
            0,
            &["src/*.ts".to_string()],
            &[],
        )
        .unwrap()],
    );
    let coverage = BaselineCoverage::planned(root, &config, &plan).unwrap();

    let low_entry = BaselineEntry {
        kind: "unproven-query".to_string(),
        file: "src/client.ts".to_string(),
        fingerprint: "0".repeat(32),
        count: 1,
        analysis_profiles: BTreeSet::from([profile_id(&profile, true)]),
    };
    assert!(!BaselineCoverage::Incomplete.checked(&low_entry));
    assert!(coverage.checked(&low_entry));

    let unprofiled = BaselineEntry {
        analysis_profiles: BTreeSet::new(),
        ..low_entry.clone()
    };
    assert!(coverage.checked(&unprofiled));

    let custom_kind = BaselineEntry {
        kind: "custom".to_string(),
        analysis_profiles: BTreeSet::new(),
        ..low_entry
    };
    assert!(coverage.checked(&custom_kind));
}

#[test]
fn validate_document_rejects_every_malformed_entry_shape() {
    use super::{io::validate, BaselineDocument, VERSION};
    let valid_entry = BaselineEntry {
        kind: "unanalyzable".to_string(),
        file: "src/a.ts".to_string(),
        fingerprint: "a".repeat(32),
        count: 1,
        analysis_profiles: BTreeSet::new(),
    };
    let check_err = |version, entries| {
        assert!(validate(&BaselineDocument { version, entries }).is_err());
    };
    check_err(VERSION + 1, vec![valid_entry.clone()]);
    check_err(
        VERSION,
        vec![BaselineEntry {
            file: "../escape.ts".to_string(),
            ..valid_entry.clone()
        }],
    );
    check_err(
        VERSION,
        vec![BaselineEntry {
            file: "src//a.ts".to_string(),
            ..valid_entry.clone()
        }],
    );
    check_err(
        VERSION,
        vec![BaselineEntry {
            kind: "unknown-kind".to_string(),
            ..valid_entry.clone()
        }],
    );
    check_err(
        VERSION,
        vec![BaselineEntry {
            kind: "advisory:   ".to_string(),
            ..valid_entry.clone()
        }],
    );
    check_err(
        VERSION,
        vec![BaselineEntry {
            fingerprint: "A".repeat(32),
            ..valid_entry.clone()
        }],
    );
    check_err(
        VERSION,
        vec![BaselineEntry {
            count: 0,
            ..valid_entry.clone()
        }],
    );
    check_err(VERSION, vec![valid_entry.clone(), valid_entry]);
}

#[test]
fn advisory_source_and_offset_helpers_handle_missing_and_invalid_inputs() {
    use crate::codebase::rules::RuleFinding;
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
        super::advisories::offsets::index(&finding("other-rule", Some("offset"))),
        None
    );
    assert_eq!(
        super::advisories::offsets::index(&finding("postgres-no-offset", None)),
        None
    );
    assert_eq!(
        super::advisories::offsets::index(&finding("postgres-no-offset", Some("offset"))),
        Some(0)
    );
    assert_eq!(
        super::advisories::offsets::index(&finding("postgres-no-offset", Some("offset#2"))),
        Some(1)
    );
    assert_eq!(
        super::advisories::offsets::index(&finding("postgres-no-offset", Some("offset#0"))),
        None
    );
    assert_eq!(
        super::advisories::offsets::index(&finding("postgres-no-offset", Some("offset#bad"))),
        None
    );
    assert_eq!(
        super::advisories::source::without_line_directive("plain code"),
        "plain code"
    );
    assert_eq!(
        super::advisories::source::without_line_directive("foo // no-mistakes-disable-line rule"),
        "foo "
    );
    assert_eq!(
        super::advisories::source::without_line_directive("foo no-mistakes-disable-line rule"),
        "foo no-mistakes-disable-line rule"
    );
    let mut cache = std::collections::BTreeMap::new();
    let sources = crate::codebase::rules::source_store_for_files(&[]);
    assert_eq!(
        super::advisories::source::line_at(
            &mut cache,
            &sources,
            Path::new("/nonexistent"),
            "missing.ts",
            1,
        ),
        ("", None)
    );
}

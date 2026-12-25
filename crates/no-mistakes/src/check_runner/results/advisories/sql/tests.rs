use super::*;
use no_mistakes::codebase::postgres::{EmbeddedSqlOptions, SqlRuleApplication};

fn merge_sql(
    advisories: &mut Vec<RuleFinding>,
    root: &Path,
    sources: &SourceStore,
    facts: &CheckFactMap,
    verdicts: &[SqlObligationVerdict],
) {
    super::merge_sql(
        advisories,
        root,
        sources,
        facts,
        &no_mistakes::config::v2::NoMistakesConfig::default(),
        verdicts,
        None,
    );
}

fn row() -> SqlObligationVerdict {
    SqlObligationVerdict {
        profile: EmbeddedSqlOptions::default(),
        rule: "policy".into(),
        application: None,
        subcheck: "first".into(),
        file: "missing.ts".into(),
        span: (0, 1),
        status: SqlVerdictStatus::Abstain,
        advisory: true,
        evidence: None,
        known_prefix: None,
        helper_lines: Vec::new(),
        residual_reasons: vec!["opaque".into()],
    }
}

#[test]
fn groups_only_matching_calls_rules_applications_and_profiles() {
    let base = row();
    let mut rows = vec![base.clone()];
    let mut other = base.clone();
    other.span = (1, 2);
    rows.push(other);
    let mut other = base.clone();
    other.rule = "other-policy".into();
    rows.push(other);
    let mut other = base.clone();
    other.application = Some(SqlRuleApplication {
        index: 0,
        name: None,
    });
    rows.push(other);
    let mut other = base.clone();
    other.profile.import_specifier = "other-profile".into();
    rows.push(other);
    let mut other = base.clone();
    other.file = "other.ts".into();
    rows.push(other);
    for (advisory, status, residual_reasons) in [
        (false, SqlVerdictStatus::Abstain, vec!["opaque".into()]),
        (true, SqlVerdictStatus::ProvenClear, vec!["opaque".into()]),
        (true, SqlVerdictStatus::Abstain, vec![]),
    ] {
        let mut ignored = base.clone();
        ignored.advisory = advisory;
        ignored.status = status;
        ignored.residual_reasons = residual_reasons;
        rows.push(ignored);
    }
    let sources = SourceStore::new(std::sync::Arc::new(
        no_mistakes::codebase::ts_source::FileInventory::from_paths(&[]),
    ));
    let mut advice = Vec::new();
    merge_sql(
        &mut advice,
        Path::new("/missing"),
        &sources,
        &CheckFactMap::default(),
        &rows,
    );
    assert_eq!(advice.len(), 6);
    assert!(advice.iter().all(|finding| finding.line == 1));
    assert!(advice.iter().all(|finding| {
        finding.message.contains("opaque") && !finding.message.contains("proved a violation")
    }));
    assert!(advice
        .iter()
        .all(|finding| !finding.message.contains("application #0")));
    let original = advice.clone();
    merge_sql(
        &mut advice,
        Path::new("/missing"),
        &sources,
        &CheckFactMap::default(),
        &[],
    );
    assert_eq!(advice, original);
}

#[test]
fn aggregation_sorts_and_deduplicates_all_residual_evidence() {
    let mut first = row();
    first.helper_lines = vec![8, 4];
    first.known_prefix = Some("SELECT ".into());
    let mut second = first.clone();
    second.subcheck = "second".into();
    second.residual_reasons = vec!["invalid".into(), "opaque".into()];
    second.helper_lines = vec![4, 2];
    second.status = SqlVerdictStatus::Violation;
    let mut advice = Vec::new();
    let sources = SourceStore::new(std::sync::Arc::new(
        no_mistakes::codebase::ts_source::FileInventory::from_paths(&[]),
    ));
    merge_sql(
        &mut advice,
        Path::new("/missing"),
        &sources,
        &CheckFactMap::default(),
        &[second.clone(), first.clone()],
    );
    assert_eq!(advice.len(), 1);
    assert_eq!(advice[0].target.as_deref(), Some("first, second"));
    assert!(advice[0]
        .message
        .contains("proved a violation, but remaining SQL is unresolved: "));
    assert!(!advice[0].message.contains("has unresolved SQL for"));
    assert!(advice[0]
        .message
        .contains("invalid; opaque; known SQL prefix \"SELECT \"; helper lines [2, 4, 8]"));
    let expected = advice.clone();
    advice.clear();
    merge_sql(
        &mut advice,
        Path::new("/missing"),
        &sources,
        &CheckFactMap::default(),
        &[first, second],
    );
    assert_eq!(advice, expected);
}

#[test]
fn low_display_locations_require_the_exact_rule_local_application() {
    use no_mistakes::codebase::check_facts::{
        collect_check_facts_with_graph_files_playwright_and_sources, CheckFactPlan,
    };
    use no_mistakes::codebase::postgres::configure_prepared_postgres_plan;
    use no_mistakes::codebase::ts_source::FileInventory;
    use std::sync::Arc;
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-no-offset/fixture/opaque-escape-sites");
    let root = no_mistakes::codebase::ts_resolver::normalize_path(&root);
    let path = root.join("src/mixed.mts");
    let mut config =
        no_mistakes::config::v2::load_v2_config(&root, Some(&root.join(".no-mistakes-mixed.yml")))
            .unwrap();
    let sources = Arc::new(SourceStore::new(Arc::new(FileInventory::from_paths(
        std::slice::from_ref(&path),
    ))));
    no_mistakes::codebase::rules::analysis_policy::prepare_rule_analysis(
        &root,
        &mut config,
        std::slice::from_ref(&path),
        &sources,
    )
    .unwrap();
    let applications = config.rule_applications("postgres-no-offset");
    for (application, effort) in applications.iter().zip([
        no_mistakes::config::v2::Effort::Low,
        no_mistakes::config::v2::Effort::Max,
    ]) {
        assert_eq!(
            config.effective_rule_analysis(application).unwrap().effort,
            effort
        );
    }
    let mut plan = CheckFactPlan::default();
    configure_prepared_postgres_plan(&root, &config, &mut plan).unwrap();
    let facts = collect_check_facts_with_graph_files_playwright_and_sources(
        &root,
        vec![path.clone()],
        Vec::new(),
        plan,
        None,
        sources.clone(),
    );
    let source = sources.read_path(&path).unwrap();
    let start = source.find("read, // MAX_SITE").unwrap() as u32;
    let mut low = row();
    low.rule = "postgres-no-offset".into();
    low.profile = EmbeddedSqlOptions::configured("@example/db", &[]);
    low.file = "src/mixed.mts".into();
    low.span = (start, start + 4);
    low.application = Some(SqlRuleApplication {
        index: 0,
        name: Some("low-helper".into()),
    });
    let mut max = low.clone();
    max.application = Some(SqlRuleApplication {
        index: 1,
        name: Some("max-helper".into()),
    });
    // The preceding other-rule application makes the low scan global index 1,
    // while its public verdict application index remains rule-local index 0.
    assert_eq!(facts.prepared_low_sql_display_line(&root, &low), Some(3));
    let mut backslash_low = low.clone();
    backslash_low.file = r"src\mixed.mts".into();
    assert_eq!(
        facts.prepared_low_sql_display_line(&root, &backslash_low),
        Some(3)
    );
    assert_eq!(facts.prepared_low_sql_display_line(&root, &max), None);
    let mut wrong = low.clone();
    wrong.rule = "postgres-no-unbounded-sql-identifier".into();
    assert_eq!(facts.prepared_low_sql_display_line(&root, &wrong), None);
    wrong = low.clone();
    wrong.span = (0, 1);
    assert_eq!(facts.prepared_low_sql_display_line(&root, &wrong), None);
    wrong = low.clone();
    wrong.file = "missing.mts".into();
    assert_eq!(facts.prepared_low_sql_display_line(&root, &wrong), None);
    let mut advice = Vec::new();
    super::merge_sql(
        &mut advice,
        &root,
        &sources,
        &facts,
        &config,
        &[low.clone(), max.clone()],
        None,
    );
    assert_eq!(advice.len(), 2);
    let low_advice = advice
        .iter()
        .find(|row| row.message.contains("application \"low-helper\" (#1): "))
        .unwrap();
    let max_advice = advice
        .iter()
        .find(|row| row.message.contains("application \"max-helper\" (#2): "))
        .unwrap();
    assert_eq!(low_advice.line, 3);
    assert_eq!(max_advice.line, 4);
    assert_eq!(
        low.span, max.span,
        "display projection must never rewrite verdict identity"
    );
}

#[test]
fn lock_policy_severity_advice_does_not_claim_sql_is_unresolved() {
    let mut violation = row();
    violation.rule = no_mistakes::codebase::rules::postgres_lock_written_rows_only::RULE_ID.into();
    violation.status = SqlVerdictStatus::Violation;
    violation.subcheck = "table-lock".into();
    violation.residual_reasons = vec!["lock only the written row".into()];
    let sources = SourceStore::new(std::sync::Arc::new(
        no_mistakes::codebase::ts_source::FileInventory::from_paths(&[]),
    ));
    let mut advice = Vec::new();
    merge_sql(
        &mut advice,
        Path::new("/missing"),
        &sources,
        &CheckFactMap::default(),
        &[violation.clone()],
    );
    assert_eq!(advice.len(), 1);
    assert_eq!(advice[0].message, "missing.ts:1: lock only the written row");
    assert!(!advice[0].message.contains("unresolved"));
    let mut unknown = violation.clone();
    unknown.status = SqlVerdictStatus::Abstain;
    unknown.subcheck = "unanalyzable".into();
    advice.clear();
    merge_sql(
        &mut advice,
        Path::new("/missing"),
        &sources,
        &CheckFactMap::default(),
        &[violation, unknown],
    );
    assert!(advice[0].message.contains("remaining SQL is unresolved"));
}

#[test]
fn body_policy_wording_does_not_change_legacy_bounded_statement_advice() {
    let sources = SourceStore::new(std::sync::Arc::new(
        no_mistakes::codebase::ts_source::FileInventory::from_paths(&[]),
    ));
    for (subcheck, expected) in [
        (
            "select",
            "proved a violation, but remaining SQL is unresolved: opaque",
        ),
        ("materialized-body", "missing.ts:1: opaque"),
    ] {
        let mut verdict = row();
        verdict.rule = no_mistakes::codebase::rules::postgres_bounded_statements::RULE_ID.into();
        verdict.subcheck = subcheck.into();
        verdict.status = SqlVerdictStatus::Violation;
        let mut advice = Vec::new();
        merge_sql(
            &mut advice,
            Path::new("/missing"),
            &sources,
            &CheckFactMap::default(),
            &[verdict],
        );
        assert_eq!(advice.len(), 1);
        assert!(advice[0].message.contains(expected), "{:?}", advice[0]);
    }
}

#[test]
fn formats_application_labels_with_one_based_indices_only_when_repeated() {
    let verdict = |index, name: Option<&str>| SqlObligationVerdict {
        application: Some(SqlRuleApplication {
            index,
            name: name.map(str::to_string),
        }),
        ..row()
    };
    let single_unnamed = verdict(0, None);
    let single_named = verdict(0, Some("reader"));
    let second_named = verdict(1, Some("writer"));
    let second_unnamed = verdict(1, None);
    assert_eq!(
        message::format_advisory(&single_unnamed, &[&single_unnamed], 3, false, false),
        "missing.ts:3: opaque"
    );
    assert_eq!(
        message::format_advisory(&single_named, &[&single_named], 3, false, false),
        "missing.ts:3: application \"reader\": opaque"
    );
    assert_eq!(
        message::format_advisory(&single_unnamed, &[&single_unnamed], 3, true, false),
        "missing.ts:3: application #1: opaque"
    );
    assert_eq!(
        message::format_advisory(&second_unnamed, &[&second_unnamed], 3, true, false),
        "missing.ts:3: application #2: opaque"
    );
    assert_eq!(
        message::format_advisory(&second_named, &[&second_named], 3, true, false),
        "missing.ts:3: application \"writer\" (#2): opaque"
    );
    let legacy = message::legacy_message(&single_named, &[&single_named], 3, false);
    assert_eq!(
        legacy,
        "missing.ts:3: policy application \"reader\" (#0) has unresolved SQL for first: opaque"
    );
}

#[test]
fn translates_rule_wording_placeholders_and_prose_prefixes() {
    let format_one = |rule: &str, reasons: &[&str]| {
        let mut r = row();
        r.rule = rule.into();
        r.residual_reasons = reasons.iter().map(|s| (*s).into()).collect();
        message::format_advisory(&r, &[&r], 2, false, false)
    };
    for rule in [
        "postgres-no-offset",
        "postgres-idempotent-insert",
        "postgres-lock-ordering",
        "postgres-conflict-ordering",
        "postgres-explicit-columns",
        "postgres-bounded-statements",
        "postgres-sql-shape-policy",
        "postgres-sql-statement-policy",
        "postgres-required-predicates",
        "postgres-generated-column-predicates",
        "postgres-no-generated-column-writes",
        "postgres-no-duplicate-keyed-lookups",
        "postgres-no-test-state-mutation",
        "postgres-no-transformed-uuid-predicates",
        "postgres-other",
    ] {
        let text = format_one(rule, &["opaque-sql-tail", "unresolved-sql-fragment"]);
        assert!(!text.contains("opaque-sql-tail"), "{rule}: {text}");
        assert!(!text.contains("unresolved-sql-fragment"), "{rule}: {text}");
        let inv_text = format_one(rule, &["invalid-sql"]);
        assert!(!inv_text.contains("invalid-sql"), "{rule}: {inv_text}");
    }
    let text = format_one(
        "postgres-sql-shape-policy",
        &[
            "SQL could not be analyzed",
            "unknown-relation-width: SELECT * spans 1 to 2",
            "unknown-row-wildcard: expand explicit columns",
            "First sentence.",
            "SQL is unanalyzable at effort low; pass a literal",
        ],
    );
    assert!(
        text.contains("SQL could not be parsed for shape policy"),
        "{text}"
    );
    assert!(text.contains("SELECT * spans 1 to 2"), "{text}");
    assert!(text.contains("expand explicit columns"), "{text}");
    assert!(text.contains("First sentence. "), "{text}");
    assert!(!text.contains("unknown-relation-width:"), "{text}");
    assert!(!text.contains("unknown-row-wildcard:"), "{text}");
    assert!(
        text.ends_with("SQL is unanalyzable at effort low; pass a literal"),
        "{text}"
    );

    assert!(
        format_one("postgres-no-offset", &["sql-variants-truncated"])
            .contains("per-site exploration limit")
    );
    let bounded_text = format_one("postgres-bounded-statements", &["unknown-relation"]);
    assert!(
        bounded_text.contains("viewBounds")
            && !bounded_text.contains("missing from the schema catalog"),
        "{bounded_text}"
    );
    let explicit_text = format_one("postgres-explicit-columns", &["unknown-relation"]);
    assert!(
        explicit_text.contains("postgresCatalog.sqlInclude"),
        "{explicit_text}"
    );

    assert_eq!(
        message::replace_placeholders(
            "WHERE id = sql_placeholder_1 AND x = sql_placeholder_12 AND a = audit_sql_placeholder_1 AND b = sql_placeholder_0 AND c = sql_placeholder_archive"
        ),
        "WHERE id = ${\u{2026}} AND x = ${\u{2026}} AND a = audit_${\u{2026}} AND b = sql_placeholder_0 AND c = sql_placeholder_archive"
    );
}

#[test]
fn old_message_based_baseline_matches_readable_advisory() {
    use no_mistakes::check_ratchet::{advisories, BaselineCoverage, BaselineEntry, BaselineReport};
    let mut verdict = row();
    verdict.rule = "postgres-no-offset".into();
    verdict.subcheck = "offset".into();
    verdict.application = Some(SqlRuleApplication {
        index: 0,
        name: None,
    });
    verdict.residual_reasons = vec!["opaque-sql-tail".into()];
    let sources = SourceStore::new(std::sync::Arc::new(
        no_mistakes::codebase::ts_source::FileInventory::from_paths(&[]),
    ));
    let config = no_mistakes::config::v2::NoMistakesConfig {
        baseline_ratchet: Some("baseline.json".into()),
        ..Default::default()
    };
    let mut advice = Vec::new();
    let mut sql_fps = SqlFingerprints::default();
    let facts = CheckFactMap::default();
    super::merge_sql(
        &mut advice,
        Path::new("/missing"),
        &sources,
        &facts,
        &config,
        &[verdict],
        Some(&mut sql_fps),
    );
    assert_eq!(advice.len(), 1);
    let old_detail =
        "postgres-no-offset application #0 has unresolved SQL for offset: opaque-sql-tail";
    let old_fp = no_mistakes::check_ratchet::fingerprint(["", old_detail]);
    let sites = advisories::sites(
        Path::new("/missing"),
        &sources,
        &facts,
        &config,
        &advice,
        &[],
        &mut sql_fps,
    );
    assert_eq!(sites.len(), 1);
    assert!(
        sites[0].legacy_fingerprints.contains(&old_fp),
        "expected old message fingerprint {old_fp} in {:?}",
        sites[0].legacy_fingerprints
    );
    let coverage =
        BaselineCoverage::planned(Path::new("/missing"), &config, &Default::default()).unwrap();
    let entries = vec![BaselineEntry {
        kind: sites[0].kind.clone(),
        file: sites[0].file.clone(),
        fingerprint: old_fp,
        count: 1,
        analysis_profiles: Default::default(),
    }];
    let (report, _) = BaselineReport::compare("baseline.json".into(), entries, sites, &coverage);
    assert_eq!(report.baselined.len(), 1, "{report:?}");
    assert!(report.new.is_empty(), "{report:?}");
    assert!(report.stale.is_empty(), "{report:?}");
}

use super::*;
use no_mistakes::check_ratchet::{advisories, BaselineCoverage, BaselineEntry, BaselineReport};
use no_mistakes::codebase::postgres::{EmbeddedSqlOptions, SqlRuleApplication};

#[test]
fn old_message_based_baseline_matches_readable_advisory() {
    let verdict = SqlObligationVerdict {
        profile: EmbeddedSqlOptions::default(),
        rule: "postgres-no-offset".into(),
        application: Some(SqlRuleApplication {
            index: 0,
            name: None,
        }),
        subcheck: "offset".into(),
        file: "missing.ts".into(),
        span: (0, 1),
        status: SqlVerdictStatus::Abstain,
        advisory: true,
        evidence: None,
        known_prefix: None,
        helper_lines: Vec::new(),
        residual_reasons: vec!["opaque-sql-tail".into()],
    };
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

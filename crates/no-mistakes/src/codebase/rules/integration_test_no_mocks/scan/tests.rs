use super::super::*;
use crate::config::v2::{
    schema::{RuleDef, RuleScope},
    NoMistakesConfig,
};

#[test]
fn unreadable_selected_source_follows_policy_and_records_gap() {
    let root = crate::test_support::rule_fixture_root("unreadable-selected-files");
    let missing = root.join("tests/integration/missing.test.ts");
    let latin1 = root.join("tests/integration/latin1.test.ts");
    let unselected = root.join("notes/unselected.txt");
    let files = vec![missing.clone(), latin1, unselected];
    let sources = crate::codebase::rules::source_store_for_files(&files);
    let snapshot = VisiblePathSnapshot::new(&root);
    let run_policy = |yaml: &str| {
        let mut config: NoMistakesConfig = serde_yaml::from_str(yaml).unwrap();
        config.rules[0].include = vec!["tests/integration/*.test.ts".into()];
        let session = AnalysisSession::disabled();
        let out = diagnostics_prepared(
            &root,
            &config,
            &files,
            (&sources, None),
            &snapshot,
            Some(&session),
            false,
        )
        .unwrap();
        (out, session.check_file_analysis_gaps())
    };
    let (report, report_gaps) =
        run_policy("rules:\n  - rule: integration-test-no-mocks\n    scope: repository\n");
    assert_eq!(report.findings.len(), 1, "{:?}", report.findings);
    assert_eq!(report.findings[0].file, "tests/integration/missing.test.ts");
    assert_eq!(report.findings[0].target.as_deref(), Some("unanalyzable"));
    assert!(report.findings[0].message.contains("cannot read source"));
    assert!(report.advisories.is_empty());
    assert_eq!(report_gaps, vec![(RULE_ID.to_string(), missing.clone())]);

    let (advise, advise_gaps) = run_policy(
        "rules:\n  - rule: integration-test-no-mocks\n    scope: repository\n    options: { unanalyzable: advise }\n",
    );
    assert!(advise.findings.is_empty());
    assert_eq!(advise.advisories, report.findings);
    assert_eq!(advise_gaps, vec![(RULE_ID.to_string(), missing.clone())]);

    let (ignore, ignore_gaps) = run_policy(
        "rules:\n  - rule: integration-test-no-mocks\n    scope: repository\n    options: { unanalyzable: ignore }\n",
    );
    assert!(ignore.findings.is_empty() && ignore.advisories.is_empty());
    assert_eq!(ignore_gaps, vec![(RULE_ID.to_string(), missing.clone())]);

    let scan_session = AnalysisSession::disabled();
    let compiled = compile_options(&Options::default()).unwrap();
    let direct = super::check_file_with_sources(
        &root,
        &missing,
        &compiled,
        &sources,
        Some(&scan_session),
        None,
    );
    assert_eq!(direct, report.findings);
    assert_eq!(
        scan_session.check_file_analysis_gaps(),
        vec![(RULE_ID.to_string(), missing)]
    );

    let unselected_only = [root.join("notes/unselected.txt")];
    let unselected_sources = crate::codebase::rules::source_store_for_files(&unselected_only);
    let config = NoMistakesConfig {
        rules: vec![RuleDef {
            rule: RULE_ID.to_string(),
            scope: Some(RuleScope::Repository),
            include: vec!["tests/integration/*.test.ts".into()],
            ..Default::default()
        }],
        ..Default::default()
    };
    let session = AnalysisSession::disabled();
    let out = diagnostics_prepared(
        &root,
        &config,
        &unselected_only,
        (&unselected_sources, None),
        &snapshot,
        Some(&session),
        false,
    )
    .unwrap();
    assert!(out.findings.is_empty() && out.advisories.is_empty());
    assert!(session.check_file_analysis_gaps().is_empty());
    assert_eq!(unselected_sources.physical_read_count(), 0);
}

use super::*;

#[test]
fn invalid_legacy_sql_alias_keeps_its_original_parser_error_at_max() {
    let execute = |effort| {
        check_runner::run_all_with_options(
            root(),
            Some("invalid-alias.yml".into()),
            None,
            false,
            false,
            check_runner::AnalysisOptions {
                effort,
                include_sql_verdicts: false,
                ..Default::default()
            },
        )
        .err()
        .unwrap()
        .to_string()
    };
    let message = execute(None);
    assert_eq!(execute(Some(Effort::Max)), message);
    assert!(message.contains("invalid-alias.yml:7:"), "{message}");
    assert!(message.contains("options.unanalyzableSql"), "{message}");
    assert!(message.contains(" REPORT "), "{message}");
}

#[test]
fn shared_unanalyzable_policies_route_actual_sql_failures_advisories_and_skips() {
    for (mode, failures, advisories) in [
        ("report", 1, 0),
        ("error", 1, 0),
        ("advise", 0, 1),
        ("ignore", 0, 0),
    ] {
        let shared = report(&format!("sql-{mode}.yml"), None);
        let legacy = report(&format!("legacy-sql-{mode}.yml"), None);
        assert_eq!(
            check_runner::json_value(&shared),
            check_runner::json_value(&legacy)
        );
        let shared = crate::test_support::without_hygiene_advisories(shared);
        assert_eq!(shared.rules.len(), failures, "{mode}");
        assert_eq!(shared.advisories.len(), advisories, "{mode}");
        assert_eq!(has_failures(&shared), failures != 0, "{mode}");
        assert!(shared.warnings.is_empty());
    }
}

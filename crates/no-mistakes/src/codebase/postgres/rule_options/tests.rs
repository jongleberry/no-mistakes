use crate::config::v2::NoMistakesConfig;

#[test]
fn catalog_counts_advise_enables_sql_verdict_storage() {
    for (mode, expected) in [("advise", true), ("ignore", false), ("fail", false)] {
        let config: NoMistakesConfig = serde_yaml::from_str(&format!(
            r#"
rules:
  - rule: postgres-catalog-counts
    scope: repository
    options:
      unanalyzableSql: {mode}
"#
        ))
        .unwrap();
        assert_eq!(
            crate::codebase::postgres::has_sql_advice(&config),
            expected,
            "{mode}"
        );
    }
}

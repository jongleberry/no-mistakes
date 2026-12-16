pub use no_mistakes_postgres_engine::rule_options::{
    fail_unanalyzable_sql, unanalyzable_sql_mode, UnanalyzableSqlMode,
};

/// The request needs a report-local proof sink when any effective SQL rule
/// application asks for non-failing residual diagnostics.
pub fn has_sql_advice(config: &crate::config::v2::NoMistakesConfig) -> bool {
    if !config
        .rule_applications("postgres-lock-written-rows-only")
        .is_empty()
    {
        return true;
    }
    if [
        "postgres-no-unbounded-sql-identifier",
        "postgres-no-mutable-sql-registry",
    ]
    .iter()
    .flat_map(|id| config.rule_applications(id))
    .any(|rule| {
        config.effective_rule_analysis(rule).is_ok_and(|policy| {
            policy.effort == crate::config::v2::Effort::Low
                && policy.unanalyzable == crate::config::v2::Unanalyzable::Advise
        })
    }) {
        return true;
    }
    const RULES: &[&str] = &[
        "postgres-no-test-state-mutation",
        "postgres-bounded-statements",
        "postgres-catalog-counts",
        "postgres-conflict-ordering",
        "postgres-explicit-columns",
        "postgres-generated-column-predicates",
        "postgres-grouping-not-aggregation",
        "postgres-idempotent-insert",
        "postgres-lock-ordering",
        "postgres-no-duplicate-keyed-lookups",
        "postgres-no-generated-column-writes",
        "postgres-no-offset",
        "postgres-no-transformed-uuid-predicates",
        "postgres-require-query-annotation",
        "postgres-required-predicates",
        "postgres-sql-shape-policy",
        "postgres-sql-statement-policy",
        "postgres-no-mutable-sql-registry",
        "postgres-no-unbounded-sql-identifier",
    ];
    let key = serde_yaml::Value::String("unanalyzableSql".to_string());
    RULES.iter().any(|id| {
        config.rule_applications(id).iter().any(|rule| {
            if *id == "postgres-grouping-not-aggregation" {
                return config.effective_rule_analysis(rule).is_ok_and(|policy| {
                    policy.unanalyzable == crate::config::v2::Unanalyzable::Advise
                });
            }
            rule.options
                .as_mapping()
                .and_then(|options| options.get(&key))
                .and_then(serde_yaml::Value::as_str)
                .is_some_and(|mode| mode.trim().eq_ignore_ascii_case("advise"))
        })
    })
}

#[cfg(test)]
mod tests;

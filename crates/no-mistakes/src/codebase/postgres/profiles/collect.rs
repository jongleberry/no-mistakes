use super::{
    scans, AnnotatedSqlProfiles, EmbeddedSqlOptions, EmbeddedSqlRuleOptions, NoMistakesConfig,
    Path, Result, RuleDef,
};
pub(super) use no_mistakes_postgres_engine::profiles::with_identifier_options;

pub(super) fn configured_embedded_sql_options_with_annotation(
    config: &NoMistakesConfig,
    rule_ids: &[&str],
) -> Result<AnnotatedSqlProfiles> {
    configured_embedded_sql_scans(config, rule_ids, None)
}

pub(super) fn configured_embedded_sql_scans(
    config: &NoMistakesConfig,
    rule_ids: &[&str],
    ratchet_root: Option<&Path>,
) -> Result<AnnotatedSqlProfiles> {
    let mut grouped = scans::EmbeddedSqlRuleScans::new();
    let mut annotation_profiles = Vec::new();
    for rule_id in rule_ids {
        for rule in config.rule_applications(rule_id) {
            if [
                "postgres-no-unbounded-sql-identifier",
                "postgres-no-mutable-sql-registry",
                "postgres-no-offset",
                "postgres-explicit-columns",
                "postgres-required-predicates",
                "postgres-no-transformed-uuid-predicates",
                "postgres-no-test-state-mutation",
            ]
            .contains(rule_id)
                && config.effective_rule_analysis(rule)?.effort == crate::config::v2::Effort::Low
            {
                continue;
            }
            let options: EmbeddedSqlRuleOptions = rule.try_rule_options()?;
            let profile = embedded_profile(rule_id, &options);
            // Legacy statement policies select only SQL files until executors
            // are explicitly configured; catalog counts also use embedded SQL
            // only for configured SQL shapes and a real executor selection.
            let catalog_embedded = *rule_id != "postgres-catalog-counts"
                || catalog_counts_scans_embedded(rule, &profile);
            if (!matches!(
                *rule_id,
                "postgres-sql-statement-policy" | "postgres-explain-write-rollback"
            ) || profile.selects_executors())
                && catalog_embedded
            {
                let annotation_seed = *rule_id == "postgres-require-query-annotation"
                    && super::annotation_effort::evaluates(config, rule)?;
                if annotation_seed {
                    annotation_profiles.push(profile.clone());
                }
                let reads_non_ts = super::non_ts_effort(config, rule)?
                    && (scans::supports_non_ts(rule_id)
                        || no_mistakes_postgres_engine::profiles::admits_sqlx_rule(
                            rule_id, &profile,
                        ));
                scans::record(
                    &mut grouped,
                    profile,
                    rule_id,
                    &options,
                    annotation_seed,
                    reads_non_ts.then_some(rule),
                    ratchet_root.map(|root| (root, config, rule)),
                )?;
            }
        }
    }
    annotation_profiles.sort();
    annotation_profiles.dedup();
    let profiles = grouped.keys().cloned().collect();
    Ok((profiles, annotation_profiles, grouped))
}

pub(super) fn catalog_counts_scans_embedded(rule: &RuleDef, profile: &EmbeddedSqlOptions) -> bool {
    crate::codebase::rules::postgres_catalog_counts::sql_complexity_shapes_requested(rule)
        && profile.selects_executors()
}

pub(super) fn embedded_profile(
    rule_id: &str,
    options: &EmbeddedSqlRuleOptions,
) -> EmbeddedSqlOptions {
    let mut profile = no_mistakes_postgres_engine::profiles::base_profile(options);
    if rule_id == "postgres-sql-shape-policy" {
        crate::codebase::rules::postgres_sql_shape_policy::configure_embedded_profile(
            &mut profile,
            &options.banned_shapes,
        );
    }
    if rule_id == "postgres-require-query-annotation" {
        profile = profile.with_sql_literal_helpers(&options.sql_literal_helpers);
    }
    if matches!(rule_id, "postgres-lock-inventory" | "postgres-lock-reason") {
        profile = profile
            .with_library_functions(&options.library_functions)
            .with_exact_constant_origins();
        profile.preserve_sql_receiver_identity = true;
    }
    if rule_id == "postgres-sql-statement-policy" && options.report_raw_sql_literals {
        profile = profile.with_exact_constant_origins();
    }
    profile = with_identifier_options(profile, rule_id, options);
    profile.track_transaction_helpers = matches!(
        rule_id,
        "postgres-lock-written-rows-only" | "postgres-lock-inventory" | "postgres-lock-reason"
    );
    profile.track_explain_write_rollback = rule_id == "postgres-explain-write-rollback";
    if profile.track_explain_write_rollback {
        let factories = options.transaction_factories.as_array();
        profile.track_explain_factory_handles = factories.is_some_and(|list| !list.is_empty());
        profile.track_explain_factory_disposal = factories.is_some_and(|list| {
            list.iter()
                .any(|factory| factory["rollbackOnDispose"] == serde_json::Value::Bool(true))
        });
    }
    if rule_id == "postgres-lock-written-rows-only" {
        use crate::codebase::rules::postgres_lock_written_rows_only::{
            REDUNDANT_PRELOCK, SHARE_LOCK_THEN_WRITE,
        };
        profile.follow_callable_transactions = true;
        profile.track_share_lock_writes = matches!(
            options
                .checks
                .get(SHARE_LOCK_THEN_WRITE)
                .and_then(serde_json::Value::as_str),
            Some("advise" | "fail")
        );
        profile.track_redundant_prelocks = options
            .checks
            .get(REDUNDANT_PRELOCK)
            .and_then(serde_json::Value::as_str)
            == Some("advise");
        profile = profile.with_transaction_executor_types(&options.transaction_executor_type_names);
    }
    profile
}

use super::{
    collect, configured_embedded_sql_options, scans, sql_patterns, Deserialize, EmbeddedSqlOptions,
    EmbeddedSqlRuleOptions, NoMistakesConfig, Path, Result, PREPARED_EMBEDDED_SQL_RULE_IDS,
};
include!("plan/bodies.rs");
mod embedded;
pub(crate) use embedded::assign_check_embedded_sql_options;
pub use embedded::assign_prepared_embedded_sql_options;
include!("plan/head_calls.rs");
/// Declare SQL projections before the shared request fact pass.
pub fn configure_prepared_postgres_plan(
    root: &Path,
    config: &NoMistakesConfig,
    plan: &mut no_mistakes_core::codebase::check_facts::CheckFactPlan,
) -> Result<()> {
    for rule in
        config.rule_applications(no_mistakes_core::codebase::rules::postgres_held_client::RULE_ID)
    {
        let scan = no_mistakes_core::codebase::postgres_analysis::scans::HeldClientScan::new(
            root, config, rule,
        )?;
        plan.postgres_held_scans.push(std::sync::Arc::new(scan));
    }
    crate::postgres::raw_sql_literals::configure_scans(root, config, plan)?;
    plan.record_general_sql_locations();
    for (index, rule) in config.rules.iter().enumerate().filter(|(_, rule)| {
        rule.enabled
            && [
                "postgres-no-unbounded-sql-identifier",
                "postgres-no-mutable-sql-registry",
                "postgres-no-offset",
                "postgres-explicit-columns",
                "postgres-required-predicates",
                "postgres-no-transformed-uuid-predicates",
                "postgres-no-test-state-mutation",
            ]
            .contains(&rule.rule.as_str())
            && config.rule_has_effective_target(rule)
    }) {
        if config.effective_rule_analysis(rule)?.effort == no_mistakes_core::config::v2::Effort::Low
        {
            let options: EmbeddedSqlRuleOptions = rule.try_rule_options()?;
            let profile = no_mistakes_postgres_engine::profiles::base_profile(&options);
            let profile = super::collect::with_identifier_options(profile, &rule.rule, &options);
            let postgres_effects = config.effects.get("postgres");
            let typed_executor_types = postgres_effects
                .map(|effects| effects.typed_executors.as_slice())
                .unwrap_or_default();
            let declared_factories = postgres_effects
                .map(|effects| effects.returned_executors.as_slice())
                .unwrap_or_default();
            // Low facts follow the same configured test/helper scope as the rule.
            let include = super::scans::include(&rule.rule, &options);
            let scan = crate::postgres::sql_identifier_syntax::plan::SqlIdentifierScan::new(
                root,
                config,
                rule,
                index,
                &include,
                &options.exclude,
            )?
            .with_typed_executor_types(typed_executor_types)
            .with_declared_factories(declared_factories);
            plan.sql_identifier_profiles
                .entry(profile)
                .or_default()
                .push(scan);
        }
    }
    let (_, annotation_options, _) = super::configured_embedded_sql_options_with_annotation(
        config,
        &["postgres-require-query-annotation"],
    )?;
    plan.query_annotation_heads |= super::annotation_effort::low_requested(config)?;
    let evaluated_annotation = !annotation_options.is_empty();
    if evaluated_annotation {
        if plan.query_annotation {
            if let Some(existing) = &mut plan.query_annotation_options {
                existing.extend(annotation_options);
                existing.sort();
                existing.dedup();
            }
        } else {
            plan.query_annotation_options = Some(annotation_options);
        }
        plan.query_annotation = true;
    }
    plan.postgres_variants |= evaluated_annotation
        || [
            "postgres-lock-ordering",
            "postgres-conflict-ordering",
            "postgres-lock-written-rows-only",
        ]
        .iter()
        .any(|id| !config.rule_applications(id).is_empty());
    let ordering = [
        "postgres-lock-ordering",
        "postgres-conflict-ordering",
        "postgres-lock-written-rows-only",
    ]
    .iter()
    .any(|id| !config.rule_applications(id).is_empty());
    plan.postgres_dml |= ordering;
    plan.postgres_exact_locations |= [
        "postgres-lock-written-rows-only",
        "postgres-lock-ordering",
        "postgres-lock-inventory",
        "postgres-lock-reason",
    ]
    .iter()
    .any(|id| !config.rule_applications(id).is_empty());
    plan.postgres_conflict_locations |= !config
        .rule_applications("postgres-conflict-ordering")
        .is_empty();
    plan.postgres_general_locations |= super::PREPARED_EMBEDDED_SQL_RULE_IDS
        .iter()
        .any(|id| *id != "postgres-conflict-ordering" && !config.rule_applications(id).is_empty());
    let dml_rules = [
        "postgres-conflict-ordering",
        "postgres-no-test-state-mutation",
        "postgres-idempotent-insert",
        "postgres-required-predicates",
        "postgres-lock-inventory",
        "postgres-lock-reason",
        "postgres-no-offset",
        "postgres-indexed-predicates",
        "postgres-no-transformed-uuid-predicates",
        "postgres-generated-column-predicates",
        "postgres-explicit-columns",
        "postgres-bounded-statements",
        "postgres-sql-shape-policy",
        "postgres-no-generated-column-writes",
        "postgres-json-relation-ids",
        "postgres-no-duplicate-keyed-lookups",
        "postgres-grouping-not-aggregation",
    ];
    plan.postgres_dml |= dml_rules
        .iter()
        .any(|id| !config.rule_applications(id).is_empty())
        || !configured_embedded_sql_options(config, &["postgres-sql-statement-policy"])?.is_empty();
    projections::configure(config, plan)?;
    let schema_rules = [
        "postgres-indexed-predicates",
        "postgres-no-transformed-uuid-predicates",
        "postgres-grouping-not-aggregation",
        "postgres-idempotent-insert",
        "postgres-generated-column-predicates",
        "postgres-no-generated-column-writes",
        "postgres-identifier-length",
        "postgres-no-add-column",
        "postgres-require-named-constraints",
        "postgres-redundant-index",
        "postgres-fk-index",
        "postgres-constraint-validate",
        "postgres-sql-statement-policy",
        "postgres-require-fk-on-delete",
    ];
    plan.postgres_schema |= schema_rules
        .iter()
        .any(|id| !config.rule_applications(id).is_empty());
    plan.postgres_sql_include
        .extend(sql_patterns(config, &schema_rules)?);
    plan.postgres_sql_include
        .extend(sql_patterns(config, &dml_rules)?);
    plan.postgres_write_sql_include
        .extend(write_patterns(config)?);
    plan.postgres_write_sql_include.sort();
    plan.postgres_write_sql_include.dedup();
    plan.postgres_sql_include.sort();
    plan.postgres_sql_include.dedup();
    super::sql_include::record_native_ratchet_scopes(
        root,
        config,
        &schema_rules,
        &dml_rules,
        plan,
    )?;
    plan.source |= [
        "postgres-no-mutable-sql-registry",
        "postgres-no-unbounded-sql-identifier",
    ]
    .iter()
    .any(|id| {
        config.rule_applications(id).iter().any(|rule| {
            config.effective_rule_analysis(rule).map_or(true, |policy| {
                policy.effort != no_mistakes_core::config::v2::Effort::Low
            })
        })
    });
    plan.raw_source |= !plan.sql_identifier_profiles.is_empty();
    Ok(())
}
mod write_patterns;
pub(super) use write_patterns::{write_patterns, write_ratchet_scopes};
pub(super) mod projections;
pub(super) use projections::{
    embedded_query_complexity_requested, grouping_requested, guard_locks_requested,
    query_complexity_requested,
};
pub(super) use projections::{sql_failure_lines_requested, trigger_sql_patterns};

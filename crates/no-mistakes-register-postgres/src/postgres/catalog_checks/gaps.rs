use super::cache::Projections;
use super::report::Reports;
use super::types::Scope;
use super::{uncertainty, CatalogCheckInputs};
use anyhow::Result;
use no_mistakes_core::config::v2::schema::RuleDef;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeSet;

pub(super) fn migration_patterns(rule: &RuleDef, live: bool, scope: &Scope) -> Option<Vec<String>> {
    (no_mistakes_core::codebase::rules::catalog_rule::uses_migration_objects(&rule.rule)
        && !live
        && scope.path.is_empty())
    .then(|| scope.migrations.clone())
}

pub(super) fn collect(
    input: &CatalogCheckInputs<'_>,
    rule: &RuleDef,
    patterns: Option<&[String]>,
    selected: Option<&str>,
    projections: &Projections,
    reports: &mut Reports,
    unresolved: &mut BTreeSet<RuleFinding>,
) -> Result<()> {
    let CatalogCheckInputs {
        root,
        files,
        config,
        ..
    } = *input;
    let strict_replay = config.strict_schema_analysis(rule)?;
    if let Some(patterns) = patterns {
        if !strict_replay {
            super::report::migration_gaps(
                reports,
                projections.replayed_state(patterns),
                &rule.rule,
                config.postgres_catalog.schema.as_deref(),
                config.effective_rule_analysis(rule)?.unanalyzable,
            );
        }
    }
    if strict_replay {
        if let Some(key) = selected {
            let filter = no_mistakes_core::codebase::rules::path_filter::RulePathFilter::new(
                root, config, rule,
            )?;
            // Strict findings are located at the migration source. Rules
            // scanning migration objects scope those migrations through
            // include, but a query rule's include scopes the query files it
            // checks — the migration evidence behind them is selected
            // separately, so its gaps must survive the filter.
            let migration_objects =
                no_mistakes_core::codebase::rules::catalog_rule::scans_migrations_directly(
                    &rule.rule,
                ) || super::scope::is_shape_rule(&rule.rule);
            if !migration_objects
                && projections
                    .unresolved
                    .get(key)
                    .is_some_and(|gaps| !gaps.is_empty())
                && !audits_schema(rule)?
                && !super::super::profiles::has_query_input(root, config, rule, files)?
            {
                return Ok(());
            }
            unresolved.extend(
                projections
                    .unresolved
                    .get(key)
                    .into_iter()
                    .flatten()
                    .filter_map(|gap| uncertainty::finding(rule, gap))
                    .filter(|finding| {
                        !migration_objects || filter.is_match(std::path::Path::new(&finding.file))
                    }),
            );
        }
    }
    Ok(())
}

/// These options check the catalog independently of any query scan.
fn audits_schema(rule: &RuleDef) -> Result<bool> {
    #[derive(Default, serde::Deserialize)]
    #[serde(default, rename_all = "camelCase")]
    struct GeneratedWriteOptions {
        extra_generated_columns: Vec<serde_yaml::Value>,
        trigger_maintained_columns: Vec<serde_yaml::Value>,
    }
    #[derive(Default, serde::Deserialize)]
    #[serde(default, rename_all = "camelCase")]
    struct RequiredPredicateOptions {
        partition_keys: String,
    }
    #[derive(Default, serde::Deserialize)]
    #[serde(default, rename_all = "camelCase")]
    struct JsonRelationOptions {
        fingerprint_name_pattern: Option<String>,
    }
    use no_mistakes_core::codebase::rules::{
        postgres_json_relation_ids as json, postgres_no_generated_column_writes as writes,
        postgres_required_predicates as predicates,
    };
    Ok(match rule.rule.as_str() {
        writes::RULE_ID => {
            let options: GeneratedWriteOptions = rule.try_rule_options()?;
            !options.extra_generated_columns.is_empty()
                || !options.trigger_maintained_columns.is_empty()
        }
        predicates::RULE_ID => {
            rule.try_rule_options::<RequiredPredicateOptions>()?
                .partition_keys
                == "require"
        }
        json::RULE_ID => rule
            .try_rule_options::<JsonRelationOptions>()?
            .fingerprint_name_pattern
            .is_some(),
        _ => false,
    })
}

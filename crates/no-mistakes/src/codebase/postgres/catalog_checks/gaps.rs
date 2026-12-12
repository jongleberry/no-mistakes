use super::cache::Projections;
use super::report::Reports;
use super::types::Scope;
use super::uncertainty;
use crate::config::v2::schema::RuleDef;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeSet;

pub(super) fn migration_patterns(rule: &RuleDef, live: bool, scope: &Scope) -> Option<Vec<String>> {
    (crate::codebase::rules::catalog_rule::uses_migration_objects(&rule.rule)
        && !live
        && scope.path.is_empty())
    .then(|| scope.migrations.clone())
}

#[expect(
    clippy::too_many_arguments,
    reason = "replay gap collection threads the rule configuration, projection cache, and report accumulators through one pass"
)]
pub(super) fn collect(
    root: &std::path::Path,
    files: &[std::path::PathBuf],
    config: &NoMistakesConfig,
    rule: &RuleDef,
    schema: Option<&str>,
    patterns: Option<&[String]>,
    selected: Option<&String>,
    projections: &Projections,
    reports: &mut Reports,
    unresolved: &mut BTreeSet<RuleFinding>,
) -> Result<()> {
    let strict_replay = config.strict_schema_analysis(rule)?;
    if let Some(patterns) = patterns {
        if !strict_replay {
            super::report::migration_gaps(
                reports,
                projections.replayed_state(patterns),
                &rule.rule,
                schema,
                config.effective_rule_analysis(rule)?.unanalyzable,
            );
        }
    }
    if strict_replay {
        if let Some(key) = selected {
            let filter =
                crate::codebase::rules::path_filter::RulePathFilter::new(root, config, rule)?;
            // Strict findings are located at the migration source. Rules
            // scanning migration objects scope those migrations through
            // include, but a query rule's include scopes the query files it
            // checks — the migration evidence behind them is selected
            // separately, so its gaps must survive the filter.
            let migration_objects =
                crate::codebase::rules::catalog_rule::scans_migrations_directly(&rule.rule)
                    || super::scope::is_shape_rule(&rule.rule);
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
    use crate::codebase::rules::{
        postgres_json_relation_ids as json, postgres_no_generated_column_writes as writes,
        postgres_required_predicates as predicates,
    };
    Ok(match rule.rule.as_str() {
        writes::RULE_ID => {
            let options: writes::Options = rule.try_rule_options()?;
            !options.extra_generated_columns.is_empty()
                || !options.trigger_maintained_columns.is_empty()
        }
        predicates::RULE_ID => {
            rule.try_rule_options::<predicates::Options>()?
                .partition_keys
                == "require"
        }
        json::RULE_ID => rule
            .try_rule_options::<json::Options>()?
            .fingerprint_name_pattern
            .is_some(),
        _ => false,
    })
}

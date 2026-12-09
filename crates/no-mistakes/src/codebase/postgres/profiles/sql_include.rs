use super::NoMistakesConfig;
use crate::codebase::postgres_analysis::scans::NativeSqlRatchetScope;
use crate::config::v2::schema::RuleDef;
use anyhow::Result;
use serde::Deserialize;
use std::{collections::BTreeSet, path::Path};

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct SqlOptions {
    sql_include: Vec<String>,
    sql_include_locked: bool,
    include: Vec<String>,
    exclude: Vec<String>,
}

impl SqlOptions {
    fn for_rule(rule: &RuleDef) -> Result<Option<Self>> {
        if match rule.rule.as_str() {
            "postgres-no-test-state-mutation" => true,
            "postgres-catalog-counts" => {
                !crate::codebase::rules::postgres_catalog_counts::sql_shapes_requested(rule)
            }
            "postgres-lock-written-rows-only" => !matches!(
                rule.options
                    .get("checks")
                    .and_then(|checks| checks.get("row-lock-in-trigger-function"))
                    .and_then(serde_yaml::Value::as_str),
                Some("advise" | "fail")
            ),
            _ => false,
        } {
            return Ok(None);
        }
        let mut options: Self = rule.try_rule_options()?;
        if rule.rule != "postgres-conflict-ordering" {
            options.sql_include = crate::codebase::postgres::profile_sql_include(
                &rule.rule,
                options.sql_include,
                options.sql_include_locked,
            );
        }
        Ok((!options.sql_include.is_empty()).then_some(options))
    }

    fn native_filters(&self, rule_id: &str) -> (&[String], &[String]) {
        match rule_id {
            "postgres-no-offset"
            | "postgres-no-duplicate-keyed-lookups"
            | "postgres-conflict-ordering" => (&[], &self.exclude),
            "postgres-explicit-columns"
            | "postgres-idempotent-insert"
            | "postgres-sql-statement-policy"
            | "postgres-required-predicates"
            | "postgres-sql-shape-policy"
            | "postgres-lock-inventory"
            | "postgres-lock-reason"
            | "postgres-lock-written-rows-only" => (&self.include, &self.exclude),
            _ => (&[], &[]),
        }
    }
}

pub(super) fn sql_patterns(config: &NoMistakesConfig, rule_ids: &[&str]) -> Result<Vec<String>> {
    let mut patterns = BTreeSet::new();
    for id in rule_ids {
        for rule in config.rule_applications(id) {
            if let Some(options) = SqlOptions::for_rule(rule)? {
                patterns.extend(options.sql_include);
            }
        }
    }
    Ok(patterns.into_iter().collect())
}

pub(super) fn record_native_ratchet_scopes(
    root: &Path,
    config: &NoMistakesConfig,
    schema_rules: &[&str],
    dml_rules: &[&str],
    plan: &mut crate::codebase::check_facts::CheckFactPlan,
) -> Result<()> {
    if config.baseline_ratchet.is_none() {
        return Ok(());
    }
    let scopes = std::sync::Arc::make_mut(&mut plan.postgres_native_ratchet_scopes);
    let ids: BTreeSet<_> = schema_rules
        .iter()
        .chain(dml_rules)
        .copied()
        .chain([
            "postgres-table-shape",
            "postgres-catalog-counts",
            "postgres-lock-written-rows-only",
        ])
        .collect();
    for id in ids {
        for rule in config.rule_applications(id) {
            if id == "postgres-redundant-index" {
                let options: crate::codebase::rules::postgres_redundant_index::Options =
                    rule.try_rule_options()?;
                if options.use_schema_catalog && !options.advise_narrower_partial_twins {
                    continue;
                }
            }
            if let Some(options) = SqlOptions::for_rule(rule)? {
                let (include, exclude) = options.native_filters(id);
                scopes.push(
                    NativeSqlRatchetScope::new(id, &options.sql_include, root, config, rule)?
                        .with_filters(include, exclude)?,
                );
            }
        }
    }
    scopes.extend(super::plan::write_ratchet_scopes(root, config)?);
    Ok(())
}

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

/// Strict replay only matters to a query application with a selected input.
/// Keep native SQL filters separate from embedded executor filters.
pub(in crate::codebase::postgres) fn has_query_input(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    files: &[std::path::PathBuf],
) -> Result<bool> {
    use crate::codebase::{
        dependencies::extract::is_indexable, postgres, rules, ts_source::relative_slash_path,
    };

    let id = rule.rule.as_str();
    if !super::PREPARED_EMBEDDED_SQL_RULE_IDS.contains(&id)
        || id == "postgres-lock-written-rows-only"
    {
        return Ok(true);
    }
    let selected = rules::selected_rule_files(root, config, rule, files)?;
    if selected.is_empty() {
        return Ok(false);
    }
    let options: super::EmbeddedSqlRuleOptions = rule.try_rule_options()?;
    let filter = rules::RuleGlobFilter::new(id, &options.include, &options.exclude)?;
    if id == "postgres-no-generated-column-writes" {
        // sqlInclude scopes the schema. The write scan independently accepts SQL files.
        if selected.iter().any(|path| {
            path.extension().is_some_and(|ext| ext == "sql")
                && filter.includes(&relative_slash_path(root, path))
        }) {
            return Ok(true);
        }
    } else if let Some(options) = SqlOptions::for_rule(rule)? {
        let (include, exclude): (&[String], &[String]) = match id {
            "postgres-bounded-statements" => (&options.include, &options.exclude),
            "postgres-grouping-not-aggregation"
            | "postgres-json-relation-ids"
            | "postgres-no-transformed-uuid-predicates" => (&[], &options.exclude),
            _ => options.native_filters(id),
        };
        let filter = rules::RuleGlobFilter::new(id, include, exclude)?;
        let sql = postgres::compile_sql_include(&options.sql_include)?;
        if selected.iter().any(|path| {
            let relative = relative_slash_path(root, path);
            filter.includes(&relative)
                && postgres::matches_sql_include_relative(path, &relative, &sql)
        }) {
            return Ok(true);
        }
    }
    let profile = super::collect::embedded_profile(id, &options);
    if !profile.selects_executors() && options.trusted_sql_tags.is_empty() {
        return Ok(false);
    }
    let non_ts = super::reads_non_ts(config, rule, &profile)?;
    Ok(selected.iter().any(|path| {
        (is_indexable(path) || (non_ts && postgres::supports_non_ts_sql(path, &profile)))
            && filter.includes(&relative_slash_path(root, path))
    }))
}

/// SQL outside an executor glob cannot establish that the glob is useful.
pub(crate) fn source_matcher(
    config: &NoMistakesConfig,
    rule: &RuleDef,
) -> Result<impl Fn(&Path, &str) -> bool> {
    use crate::codebase::{dependencies::extract::is_indexable, postgres};
    let profile = super::embedded_profile_for_rule(rule)?;
    let non_ts = super::reads_non_ts(config, rule, &profile)?;
    let sql = SqlOptions::for_rule(rule)?
        .map(|options| postgres::compile_sql_include(&options.sql_include))
        .transpose()?;
    let writes = rule.rule == "postgres-no-generated-column-writes";
    Ok(move |path: &Path, relative: &str| {
        is_indexable(path)
            || (non_ts && postgres::supports_non_ts_sql(path, &profile))
            || (writes && path.extension().is_some_and(|ext| ext == "sql"))
            || sql
                .as_ref()
                .is_some_and(|globs| postgres::matches_sql_include_relative(path, relative, globs))
    })
}

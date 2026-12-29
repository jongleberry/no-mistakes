use super::super::{collect, reads_non_ts, EmbeddedSqlOptions, EmbeddedSqlRuleOptions};
use super::{NoMistakesConfig, Path, Result, RuleDef, SqlOptions};

/// SQL outside an executor glob cannot establish that the glob is useful.
pub(crate) fn source_matcher(
    config: &NoMistakesConfig,
    rule: &RuleDef,
) -> Result<impl Fn(&Path, &str) -> bool> {
    use crate::codebase::rules::postgres_no_test_state_mutation as mutation;
    use crate::codebase::{dependencies::extract::is_indexable, postgres};
    let mutation_scope = if rule.rule == mutation::RULE_ID {
        let allow_rust =
            config.effective_rule_analysis(rule)?.effort != crate::config::v2::Effort::Low;
        Some((
            mutation::CompiledOptions::new(&rule.try_rule_options()?)?,
            allow_rust,
        ))
    } else {
        None
    };
    let options = rule.try_rule_options()?;
    let profile = collect::embedded_profile(&rule.rule, &options);
    let js = reads_js(rule, &options, &profile);
    let non_ts = reads_non_ts(config, rule, &profile)?;
    let sql = match rule.rule.as_str() {
        // The rollback scanner opts in to SQL files explicitly. Keep the
        // catalog's default SQL glob out of this rule's input selection.
        "postgres-explain-write-rollback" => {
            let options: SqlOptions = rule.try_rule_options()?;
            (!options.sql_include.is_empty()).then_some(options)
        }
        "postgres-require-query-annotation"
        | "postgres-no-mutable-sql-registry"
        | "postgres-no-unbounded-sql-identifier"
        | "postgres-lock-ordering" => None,
        _ => SqlOptions::for_rule(rule)?,
    };
    let sql = sql
        .map(|options| postgres::compile_sql_include(&options.sql_include))
        .transpose()?;
    let writes = rule.rule == "postgres-no-generated-column-writes";
    Ok(move |path: &Path, relative: &str| {
        if let Some((scope, allow_rust)) = &mutation_scope {
            return scope.includes_relative(path, relative, *allow_rust);
        }
        (js && is_indexable(path))
            || (non_ts && postgres::supports_non_ts_sql(path, &profile))
            || (writes && path.extension().is_some_and(|ext| ext == "sql"))
            || sql
                .as_ref()
                .is_some_and(|globs| postgres::matches_sql_include_relative(path, relative, globs))
    })
}

fn reads_js(
    rule: &RuleDef,
    options: &EmbeddedSqlRuleOptions,
    profile: &EmbeddedSqlOptions,
) -> bool {
    let executors = profile.selects_executors();
    match rule.rule.as_str() {
        "postgres-explain-write-rollback" => executors,
        "postgres-sql-statement-policy" => executors || options.report_raw_sql_literals,
        "postgres-catalog-counts" => collect::catalog_counts_scans_embedded(rule, profile),
        "postgres-lock-inventory" | "postgres-lock-reason" => {
            executors
                || !profile.trusted_sql_tags.is_empty()
                || rule
                    .options
                    .get("helpers")
                    .and_then(serde_yaml::Value::as_sequence)
                    .is_some_and(|helpers| !helpers.is_empty())
        }
        _ => {
            executors
                || !profile.trusted_sql_tags.is_empty()
                || !profile.raw_sql_tags.is_empty()
                || !profile.sql_literal_helpers.is_empty()
                || rule.options.get("executorNames").is_none()
        }
    }
}

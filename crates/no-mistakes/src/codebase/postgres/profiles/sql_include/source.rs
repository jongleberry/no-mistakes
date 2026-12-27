use super::super::{embedded_profile_for_rule, reads_non_ts};
use super::{NoMistakesConfig, Path, Result, RuleDef, SqlOptions};

/// SQL outside an executor glob cannot establish that the glob is useful.
pub(crate) fn source_matcher(
    config: &NoMistakesConfig,
    rule: &RuleDef,
) -> Result<impl Fn(&Path, &str) -> bool> {
    use crate::codebase::{dependencies::extract::is_indexable, postgres};
    let profile = embedded_profile_for_rule(rule)?;
    let non_ts = reads_non_ts(config, rule, &profile)?;
    let sql = if matches!(
        rule.rule.as_str(),
        "postgres-require-query-annotation"
            | "postgres-no-mutable-sql-registry"
            | "postgres-no-unbounded-sql-identifier"
            | "postgres-lock-ordering"
    ) {
        None
    } else {
        SqlOptions::for_rule(rule)?
    };
    let sql = sql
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

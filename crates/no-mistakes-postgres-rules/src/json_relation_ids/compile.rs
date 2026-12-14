use super::{CompiledOptions, RuleOptions, RULE_ID};
use anyhow::{bail, Result};
use no_mistakes_postgres_engine::{
    AllowList, CatalogObjectRef, EmbeddedSqlOptions, PostgresSchemaOptions,
};
use no_mistakes_postgres_sql::sql_include_policy::effective_sql_include;
use no_mistakes_rule_kernel::path_filter::GlobMatcher;
use regex::Regex;

pub fn compile_options(opts: &RuleOptions) -> Result<CompiledOptions> {
    for (key, column) in &opts.key_column_map {
        if key.trim().is_empty() {
            bail!("{RULE_ID} option keyColumnMap: key must not be empty");
        }
        if column.trim().is_empty() {
            bail!("{RULE_ID} option keyColumnMap: column for {key} must not be empty");
        }
    }
    let id_key_pattern = pattern("idKeyPattern", opts.id_key_pattern.as_deref())?;
    let fingerprint_name_pattern = pattern(
        "fingerprintNamePattern",
        opts.fingerprint_name_pattern.as_deref(),
    )?;
    let allow = AllowList::compile(RULE_ID, opts.allow.clone())?;
    for entry in &opts.allow {
        let valid_column = entry
            .object
            .strip_prefix("column:")
            .is_some_and(AllowList::valid_column_selector);
        let valid_table = matches!(
            entry.object.parse::<CatalogObjectRef>(),
            Ok(CatalogObjectRef::Table(_))
        );
        if !(valid_column || valid_table) || entry.object.matches(':').count() != 1 {
            bail!(
                "{RULE_ID} option allow: invalid object ref {}",
                entry.object
            );
        }
    }
    GlobMatcher::new(&opts.sql_include, &format!("{RULE_ID} sqlInclude"))?;
    Ok(CompiledOptions {
        allow,
        schema_catalog_path: opts.schema_catalog_path.clone(),
        id_key_pattern,
        key_column_map: opts.key_column_map.clone(),
        fingerprint_name_pattern,
        include: GlobMatcher::new(&opts.include, &format!("{RULE_ID} include"))?,
        exclude: GlobMatcher::new(&opts.exclude, &format!("{RULE_ID} exclude"))?,
        schema: PostgresSchemaOptions {
            sql_include: effective_sql_include(&opts.sql_include, opts.sql_include_locked),
        },
        embedded: EmbeddedSqlOptions::configured(&opts.import_specifier, &opts.executor_names)
            .with_extra_executor_names(opts.extra_executor_names.as_deref())
            .with_exclude_executor_names(&opts.exclude_executor_names)
            .with_scoped_executors(&opts.executor_factory_names, &opts.executor_type_names)
            .with_trusted_sql_tags(&opts.trusted_sql_tags),
    })
}

fn pattern(name: &str, raw: Option<&str>) -> Result<Option<Regex>> {
    raw.map(|raw| {
        if name == "idKeyPattern" && raw.is_empty() {
            bail!("{RULE_ID} option {name}: must not be empty");
        }
        Regex::new(raw).map_err(|error| anyhow::anyhow!("{RULE_ID} option {name}: {error}"))
    })
    .transpose()
}

#[cfg(test)]
mod tests;

use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::postgres::{collect_prepared_schema_facts, PostgresSchemaOptions};
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::NoMistakesConfig;
use anyhow::Context;
use no_mistakes_postgres_rules::redundant_index::Options as EvalOptions;
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

mod catalog;

pub use no_mistakes_postgres_rules::redundant_index::RULE_ID;

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Options {
    pub(crate) schema_catalog_path: String,
    pub(crate) use_schema_catalog: bool,
    pub(crate) sql_include: Vec<String>,
    #[serde(default)]
    pub(crate) sql_include_locked: bool,
    pub(crate) allow_directive: String,
    pub(crate) allowed_indexes: Vec<String>,
    pub(crate) advise_narrower_partial_twins: bool,
    pub(crate) narrower_partial_twin_reasons: BTreeMap<String, String>,
    pub(crate) detect_repeated_definitions: bool,
}

struct CompiledOptions {
    schema: PostgresSchemaOptions,
    eval: EvalOptions,
    narrower_partial_twin_reasons: BTreeMap<String, String>,
}

super::prepared_rule_entrypoints!(super::check_prepared_sql_rule);

pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    facts: &CheckFactMap,
) -> anyhow::Result<Vec<RuleFinding>> {
    let mut catalog_findings = std::collections::BTreeMap::new();
    super::run_rule_applications(config, RULE_ID, |rule| {
        let options: Options = rule.try_rule_options()?;
        let compiled = compile_options(&options);
        let path = &options.schema_catalog_path;
        anyhow::ensure!(
            !options.use_schema_catalog || !path.is_empty(),
            "{RULE_ID}: useSchemaCatalog requires schemaCatalogPath"
        );
        anyhow::ensure!(
            !options.advise_narrower_partial_twins || options.use_schema_catalog,
            "{RULE_ID}: adviseNarrowerPartialTwins requires useSchemaCatalog"
        );
        anyhow::ensure!(
            !options.detect_repeated_definitions || !options.use_schema_catalog,
            "{RULE_ID}: detectRepeatedDefinitions requires SQL-file mode (useSchemaCatalog: false)"
        );
        anyhow::ensure!(
            options
                .narrower_partial_twin_reasons
                .iter()
                .all(|(name, reason)| !name.trim().is_empty() && !reason.trim().is_empty()),
            "{RULE_ID}: narrowerPartialTwinReasons requires an index name and a nonempty reason"
        );
        if !options.use_schema_catalog {
            let files =
                super::selected_rule_files_with_sources(root, config, rule, all_files, sources)?;
            return scan_sql(root, &compiled, &files, sources, facts);
        }
        let Some(schema) = super::selected_schema_catalog(root, config, rule, facts, path)? else {
            return Ok(Vec::new());
        };
        let mut findings = if options.advise_narrower_partial_twins {
            let files =
                super::selected_rule_files_with_sources(root, config, rule, all_files, sources)?;
            catalog::twins::Context {
                root,
                files: &files,
                sources,
                facts,
                options: &compiled,
            }
            .advise(path, schema)?
        } else {
            Vec::new()
        };
        let redundant = match catalog_findings.entry(path.clone()) {
            std::collections::btree_map::Entry::Occupied(entry) => entry.into_mut(),
            std::collections::btree_map::Entry::Vacant(entry) => {
                entry.insert(catalog::scan(schema)?)
            }
        };
        findings.extend(catalog::findings(path, redundant, &compiled));
        Ok(findings)
    })
}

fn scan_sql(
    root: &Path,
    opts: &CompiledOptions,
    files: &[PathBuf],
    sources: &SourceStore,
    facts: &CheckFactMap,
) -> anyhow::Result<Vec<RuleFinding>> {
    let prepared = collect_prepared_schema_facts(root, files, &opts.schema, facts)
        .context(format!("{RULE_ID} failed to collect PostgreSQL facts"))?;
    let checked = prepared
        .iter()
        .map(|file| file.ddl_facts())
        .filter(|file| file.unanalyzable_statements.is_empty())
        .map(|file| file.path.clone())
        .collect::<Vec<_>>();
    let scope = super::allow_audit::CheckedScope::new(root, Some(sources), &checked);
    let audit_stale = !opts.schema.sql_include.is_empty()
        && opts
            .schema
            .sql_include
            .iter()
            .all(|pattern| scope.glob(pattern));
    Ok(no_mistakes_postgres_rules::redundant_index::evaluate(
        root,
        &prepared,
        sources,
        &opts.eval,
        audit_stale,
    ))
}

fn compile_options(opts: &Options) -> CompiledOptions {
    CompiledOptions {
        schema: super::schema_options(&opts.sql_include, opts.sql_include_locked),
        eval: EvalOptions::new(
            &opts.allow_directive,
            opts.allowed_indexes.iter().cloned(),
            opts.detect_repeated_definitions,
        ),
        narrower_partial_twin_reasons: opts.narrower_partial_twin_reasons.clone(),
    }
}

fn sql_rel(root: &Path, path: &Path) -> String {
    relative_slash_path(root, path)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;

use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::postgres::PostgresSchemaOptions;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::NoMistakesConfig;
use no_mistakes_postgres_rules::redundant_index::{
    catalog, MigrationRunner, Options as EvalOptions,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

mod twins;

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
    pub(crate) migration_runner: Option<MigrationRunner>,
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
            options.migration_runner.is_none() || options.detect_repeated_definitions,
            "{RULE_ID}: migrationRunner requires detectRepeatedDefinitions: true"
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
            twins::Context {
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
            std::collections::btree_map::Entry::Vacant(entry) => entry.insert(catalog::scan(
                schema,
                facts.catalog_projection_path(path).is_some(),
            )?),
        };
        findings.extend(catalog::findings(
            facts.catalog_report_path(path),
            redundant,
            &compiled.eval,
        ));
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
    let (prepared, audit_stale) = super::collect_schema_facts_with_stale_audit(
        root,
        files,
        &opts.schema,
        sources,
        facts,
        RULE_ID,
    )?;
    Ok(no_mistakes_postgres_rules::redundant_index::evaluate(
        root,
        &prepared,
        sources,
        &opts.eval,
        audit_stale,
    ))
}

fn compile_options(opts: &Options) -> CompiledOptions {
    let mut eval = EvalOptions::new(
        &opts.allow_directive,
        opts.allowed_indexes.iter().cloned(),
        opts.detect_repeated_definitions,
    );
    eval.migration_runner = opts.migration_runner.unwrap_or_default();
    CompiledOptions {
        schema: super::schema_options(&opts.sql_include, opts.sql_include_locked),
        eval,
        narrower_partial_twin_reasons: opts.narrower_partial_twin_reasons.clone(),
    }
}

fn sql_rel(root: &Path, path: &Path) -> String {
    relative_slash_path(root, path)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;

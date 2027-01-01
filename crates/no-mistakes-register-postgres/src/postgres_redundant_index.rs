use crate::postgres::{postgres_sql_paths, SchemaCatalog};
use crate::CheckFactMapPostgresExt as _;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_core::config::v2::{NoMistakesConfig, Unanalyzable};
use no_mistakes_postgres_rules::redundant_index::{catalog, twins, RuleOptions};
pub(crate) use no_mistakes_postgres_rules::redundant_index::{compile_options, CompiledOptions};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub(crate) use no_mistakes_postgres_rules::redundant_index::RuleOptions as Options;
pub use no_mistakes_postgres_rules::redundant_index::RULE_ID;

super::prepared_rule_entrypoints!(super::check_prepared_sql_rule);

pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    facts: &CheckFactMap,
) -> anyhow::Result<Vec<RuleFinding>> {
    let mut catalog_findings = BTreeMap::new();
    super::run_rule_applications(config, RULE_ID, |rule| {
        let options: RuleOptions = rule.try_rule_options()?;
        options.validate()?;
        let mut compiled = compile_options(&options);
        compiled.eval.config =
            super::config_diagnostic::config_entries(root, config, sources, rule);
        if let Some(schema) = &config.postgres_catalog.schema {
            compiled.eval.default_schema.clone_from(schema);
        }
        let path = &options.schema_catalog_path;
        if !options.use_schema_catalog {
            let files =
                super::selected_rule_files_with_sources(root, config, rule, all_files, sources)?;
            let policy = config.effective_rule_analysis(rule)?.unanalyzable;
            return scan_sql(root, &compiled, &files, sources, facts, policy);
        }
        let Some(schema) = super::selected_schema_catalog(root, config, rule, facts, path)? else {
            return Ok(Vec::new());
        };
        let mut findings = if options.advise_narrower_partial_twins && !schema.is_migration_only() {
            let files =
                super::selected_rule_files_with_sources(root, config, rule, all_files, sources)?;
            advise_narrower_twins(root, path, schema, &files, sources, facts, &compiled)?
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
        findings.extend(catalog::findings_for_catalog(
            facts.catalog_report_path(path),
            redundant,
            &compiled.eval,
            schema,
        ));
        Ok(findings)
    })
}

fn advise_narrower_twins(
    root: &Path,
    catalog_path: &str,
    schema: &SchemaCatalog,
    files: &[PathBuf],
    sources: &SourceStore,
    facts: &CheckFactMap,
    compiled: &CompiledOptions,
) -> anyhow::Result<Vec<RuleFinding>> {
    let sql_paths = if compiled.schema.sql_include.is_empty() {
        Vec::new()
    } else {
        postgres_sql_paths(root, files, &compiled.schema)?
    };
    let mut inputs = Vec::with_capacity(sql_paths.len());
    for path in &sql_paths {
        inputs.push(match facts.postgres_readable_schema(path)? {
            Some(facts) => twins::SchemaInput::Facts(facts),
            None => twins::SchemaInput::Unreadable(path.as_path()),
        });
    }
    let projection = facts
        .catalog_projection_path(catalog_path)
        .unwrap_or(Some(catalog_path));
    let report_path = projection.unwrap_or_else(|| facts.catalog_report_path(catalog_path));
    let catalog_file =
        projection.map(|path| no_mistakes_invocation::RepoPath::resolve_os_path(root, path));
    let evaluation = twins::evaluate(
        root,
        twins::CatalogInput {
            path: report_path,
            file: catalog_file.as_deref(),
            schema,
        },
        &inputs,
        sources,
        &compiled.eval.allow_directive,
        &compiled.narrower_partial_twin_reasons,
    )?;
    for advisory in evaluation.advisories {
        facts.record_sql_advisory(advisory);
    }
    Ok(evaluation.failures)
}

fn scan_sql(
    root: &Path,
    opts: &CompiledOptions,
    files: &[PathBuf],
    sources: &SourceStore,
    facts: &CheckFactMap,
    policy: Unanalyzable,
) -> anyhow::Result<Vec<RuleFinding>> {
    let (prepared, audit_stale) = super::collect_schema_facts_with_stale_audit(
        root,
        files,
        &opts.schema,
        sources,
        facts,
        RULE_ID,
    )?;
    Ok(
        no_mistakes_postgres_rules::redundant_index::scan::evaluate_with_gaps(
            root,
            &prepared,
            sources,
            &opts.eval,
            audit_stale,
            |gap, source| match policy {
                Unanalyzable::Report | Unanalyzable::Error => Some(gap),
                Unanalyzable::Ignore => None,
                Unanalyzable::Advise => {
                    let sink = super::native_sql_advice::CoreAdvisorySink(
                        facts as &dyn no_mistakes_core::codebase::check_facts::SqlFactContext,
                    );
                    super::native_sql_advice::NativeSqlAdvice::new(source).record_subcheck(
                        &sink,
                        RULE_ID,
                        &Default::default(),
                        &gap.file,
                        gap.line,
                        ("index-comparison", &gap.message),
                    );
                    None
                }
            },
        ),
    )
}

#[cfg(test)]
mod tests;

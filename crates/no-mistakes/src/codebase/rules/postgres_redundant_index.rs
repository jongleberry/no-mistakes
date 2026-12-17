use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::postgres::{postgres_sql_paths, SchemaCatalog};
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::NoMistakesConfig;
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
        let compiled = compile_options(&options);
        let audit = super::allow_audit::AllowAudit::new(
            root,
            config,
            rule,
            Some(sources),
            "allowedIndexes",
            options.allowed_indexes.len(),
        );
        let path = &options.schema_catalog_path;
        if !options.use_schema_catalog {
            let files =
                super::selected_rule_files_with_sources(root, config, rule, all_files, sources)?;
            return scan_sql(root, &compiled, &files, sources, facts, &audit, &options.allowed_indexes);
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
        let proven = catalog::audit_entry_proven(redundant, &compiled.eval, schema);
        let scope_proven = super::catalog_rule::migration_object_scope_unfiltered(rule, schema)
            && schema.skipped().is_empty();
        compiled.eval.usage.copy_marks_into(&audit.usage);
        findings.extend(audit.finish(
            |index| scope_proven && proven[index],
            |index| options.allowed_indexes[index].clone(),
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
    audit: &super::allow_audit::AllowAudit,
    selectors: &[String],
) -> anyhow::Result<Vec<RuleFinding>> {
    let (prepared, audit_stale) = super::collect_schema_facts_with_stale_audit(
        root,
        files,
        &opts.schema,
        sources,
        facts,
        RULE_ID,
    )?;
    let mut findings = no_mistakes_postgres_rules::redundant_index::evaluate(
        root,
        &prepared,
        sources,
        &opts.eval,
    );
    opts.eval.usage.copy_marks_into(&audit.usage);
    findings.extend(audit.finish(|_| audit_stale, |index| selectors[index].clone()));
    Ok(findings)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;

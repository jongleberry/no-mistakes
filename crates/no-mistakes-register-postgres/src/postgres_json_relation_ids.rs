use crate::postgres::{prepared::rust_sql, statements::SqlFactSite, AllowList, SchemaCatalog};
use crate::CheckFactMapPostgresExt as _;
use anyhow::Result;
use no_mistakes_core::codebase::{
    check_facts::{CheckFactMap, QueryApplication, SqlFactContext as _},
    dependencies::extract::is_indexable,
    rules::{PostgresFindings, VariantFindingDedup},
    ts_source::{relative_slash_path, SourceStore},
};
use no_mistakes_core::config::v2::{NoMistakesConfig, Unanalyzable};
use no_mistakes_postgres_rules::json_relation_ids::{
    bind_allow_list, json_finding, scan_fingerprints, suppress_allowed, unknown_explain_sites,
    unread_findings, written_statements, CompiledOptions, JsonColumns,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
use rayon::prelude::*;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub(crate) use no_mistakes_postgres_rules::json_relation_ids::compile;
pub(crate) use no_mistakes_postgres_rules::json_relation_ids::RuleOptions as Options;
pub use no_mistakes_postgres_rules::json_relation_ids::RULE_ID;

super::prepared_rule_entrypoints!(super::check_prepared_sql_rule);

pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    facts: &CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    let all: Result<Vec<PostgresFindings>> = config
        .rule_applications(RULE_ID)
        .into_par_iter()
        .enumerate()
        .map(|(index, rule)| {
            let opts: Options = rule.try_rule_options()?;
            let compiled = compile::compile_options(&opts)?;
            if compiled.id_key_pattern.is_none() && compiled.fingerprint_name_pattern.is_none() {
                return Ok(PostgresFindings::default());
            }
            let files = super::selected_rule_files(root, config, rule, all_files)?;
            let allow_rust = config.requested_rule_analysis(rule)?.effort
                != no_mistakes_core::config::v2::Effort::Low;
            let scope = super::allow_audit::CheckedScope::new(root, Some(sources), &files);
            let sql_paths = crate::postgres::postgres_sql_paths(root, &files, &compiled.schema)?;
            let sql = no_mistakes_core::codebase::check_facts::PathMembership::new(&sql_paths);
            let files = files
                .into_iter()
                .filter(|path| {
                    let rel = relative_slash_path(root, path);
                    let indexable = is_indexable(Path::new(&rel))
                        || (allow_rust && rust_sql::supports(path, &compiled.embedded));
                    compiled.includes(&rel, sql.contains(path), indexable)
                })
                .collect::<Vec<_>>();
            let audit = super::allow_audit::AllowAudit::new(
                root,
                config,
                rule,
                Some(sources),
                "allow",
                opts.allow.len(),
            );
            let unread = config.effective_rule_analysis(rule)?.unanalyzable;
            let (mut findings, bound_allow) = scan(
                root,
                &compiled,
                &files,
                sources,
                facts,
                unread != Unanalyzable::Ignore,
                &audit.usage,
            )?;
            if compiled.id_key_pattern.is_some() && unread != Unanalyzable::Ignore {
                let application = QueryApplication::direct(config, rule, index, unread);
                let columns = JsonColumns::new(schema_catalog(&compiled, facts)?);
                for path in &files {
                    let rel = relative_slash_path(root, path);
                    if is_indexable(Path::new(&rel)) {
                        let embedded = facts.embedded_sql(path, &compiled.embedded)?;
                        for (span, mut finding) in unread_findings(&rel, embedded, &columns) {
                            facts.record_query_gap(
                                &mut finding,
                                span,
                                crate::postgres::SqlResidualReason::OpaqueSqlTail,
                                &application,
                                String::new(),
                            );
                            findings.push(finding);
                        }
                    }
                }
                findings.sort();
            }
            findings.extend(audit.finish(
                |index| {
                    bound_allow.column_selector_is_ambiguous(index)
                        || (compiled.id_key_pattern.is_none()
                            && scope.exact(&compiled.schema_catalog_path))
                },
                |index| opts.allow[index].object.clone(),
            ));
            Ok(findings)
        })
        .collect();
    let findings: PostgresFindings = all?.into_iter().flatten().collect();
    Ok(findings.finish())
}

fn schema_catalog<'a>(
    opts: &CompiledOptions,
    facts: &'a CheckFactMap,
) -> Result<Option<&'a SchemaCatalog>> {
    (!opts.schema_catalog_path.trim().is_empty())
        .then(|| facts.postgres_schema_catalog(&opts.schema_catalog_path))
        .transpose()
}

fn scan(
    root: &Path,
    opts: &CompiledOptions,
    files: &[PathBuf],
    sources: &SourceStore,
    facts: &CheckFactMap,
    report_unknown: bool,
    usage: &no_mistakes_rule_kernel::allow_usage::AllowUsage,
) -> Result<(PostgresFindings, AllowList)> {
    let catalog = schema_catalog(opts, facts)?;
    let mut selected = Vec::new();
    if opts.id_key_pattern.is_some() {
        for path in files {
            let rel = relative_slash_path(root, path);
            let profile = (!rel.ends_with(".sql")).then_some(&opts.embedded);
            let statements = match facts.postgres_statements(path, profile) {
                Ok(statements) => statements,
                Err(_) if profile.is_none() && facts.postgres().sql_source_not_found(path) => {
                    continue
                }
                Err(error) => return Err(error),
            };
            let embedded = is_indexable(Path::new(&rel))
                .then(|| facts.embedded_sql(path, &opts.embedded))
                .transpose()?;
            let written = embedded.map(written_statements).unwrap_or_default();
            selected.push((path, rel, statements, written, embedded));
        }
    }
    let statement_slices: Vec<_> = selected
        .iter()
        .flat_map(|(_, _, statements, written, _)| [*statements, written.as_slice()])
        .collect();
    let allow = bind_allow_list(opts.allow.clone(), catalog, &statement_slices);
    let allowed = |table: &str, column: &str| suppress_allowed(&allow, usage, table, column);
    let mut findings = PostgresFindings::default();
    if let Some(catalog) = catalog {
        findings.extend(scan_fingerprints(
            opts,
            catalog,
            facts.catalog_report_path(&opts.schema_catalog_path),
            &allowed,
        ));
    }
    // Literal JSON documents give every key the same SQL token origin. Keep
    // separate key identities while still deduplicating repeated branch variants.
    let mut dedup = BTreeMap::new();
    let mut explain_dedup = VariantFindingDedup::for_root(root, sources);
    for (path, rel, statements, written, embedded) in &selected {
        let source = sources.read_source_path(path)?;
        for statement in statements.iter().chain(written) {
            if report_unknown {
                for (site, finding) in unknown_explain_sites(rel, *embedded, statement) {
                    explain_dedup.push(&mut findings, statement, site, Some(&source), finding);
                }
            }
            for (index, write) in statement.json_writes.iter().enumerate() {
                if let Some(finding) = json_finding(rel, opts, catalog, write, &allowed) {
                    dedup
                        .entry(&write.key)
                        .or_insert_with(|| VariantFindingDedup::for_root(root, sources))
                        .push(
                            &mut findings,
                            statement,
                            SqlFactSite::JsonWrite(index),
                            Some(&source),
                            finding,
                        );
                }
            }
        }
    }
    findings.sort();
    Ok((findings, allow))
}

#[cfg(test)]
mod tests;

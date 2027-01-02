use crate::postgres::{
    self,
    check_analysis::{self, file, relative_scope},
    sql_identifier_syntax::{helper_recovery::ApplicationKey, Input},
};
use crate::CheckFactMapPostgresExt as _;
use crate::CheckFileFactsPostgresExt as _;
use no_mistakes_core::codebase::{
    check_facts::CheckFactMap,
    postgres::{EmbeddedSqlKind, EmbeddedSqlOptions},
    postgres_analysis::{DirectiveSqlSite, Hooks},
    ts_source::{byte_offset_to_line, SourceStore},
};
use std::path::Path;

pub static ANALYSIS_HOOKS: Hooks = Hooks {
    collect_program: file::collect_program,
    retain_source: file::policy_selected,
    recover_program: file::recover_program,
    failed_source: file::failed_source,
    project: relative_scope::project_relative_executor_scopes,
    prepare: check_analysis::prepare,
    count_unproven: relative_scope::count_unproven_in_view,
    ratchet_sites: postgres::ratchet::collect,
    ratchet_input_failures: postgres::ratchet::input_failures,
    ratchet_sql_digest: postgres::ratchet::advisory_digest,
    ratchet_sql_line_digest: postgres::ratchet::line_digest,
    unproven_sites: relative_scope::unproven_sites,
    needs_import_support: file::needs_import_support,
    needs_importer_evidence: file::needs_importer_evidence,
    literal_import_specifiers: file::literal_import_specifiers,
    configure_profiles: check_analysis::configure_profiles,
    configure_plan: postgres::configure_prepared_postgres_plan,
    configure_helper_scope: postgres::configure_lock_inventory_helper_call_sites,
    configure_catalog_supplement: postgres::configure_catalog_supplement_plan,
    assign_embedded_sql_options: postgres::assign_prepared_embedded_sql_options,
    configured_embedded_sql_options: postgres::configured_embedded_sql_options,
    configured_schema_catalog_paths: postgres::configured_schema_catalog_paths,
    helper_call_site_files: postgres::helper_call_site_files,
    has_migration_scope: postgres::has_migration_scope,
    is_shape_rule: postgres::is_shape_rule,
    has_sql_advice: postgres::has_sql_advice,
    executor_config_warnings: postgres::executor_config_warnings,
    prepare_rule_sql_facts: postgres::prepare_rule_sql_facts,
    prepare_embedded_sql_facts: postgres::prepare_embedded_sql_facts,
    embedded_sql: check_analysis::map::embedded_sql,
    postgres_statements: check_analysis::map::postgres_statements,
    low_sql_embedded: |facts, path, profile, rule, index| {
        postgres::sql_identifier_syntax::statement_policy::projection(
            facts, path, profile, rule, index,
        )
        .map(|value| &value.embedded)
    },
    low_sql_statements: |facts, path, profile, rule, index| {
        postgres::sql_identifier_syntax::statement_policy::projection(
            facts, path, profile, rule, index,
        )
        .map(|value| value.statements.as_slice())
    },
    embedded_parse_failures: |facts| facts.postgres().embedded_parse_failures.as_slice(),
    has_explain_write_rollback: |facts, path| {
        facts.postgres().explain_write_rollback.contains_key(path)
    },
    has_catalog_projections: |facts| facts.has_catalog_projections(),
    catalog_checks: postgres::catalog_checks,
    catalog_report_path: |facts, alias| facts.catalog_report_path(alias),
    catalog_matches_path: |facts, alias, matches| facts.catalog_matches_path(alias, matches),
    postgres_schema_catalog: |facts, path| facts.postgres_schema_catalog(path),
    deferred_postgres_warnings: |facts| facts.deferred_postgres_warnings(),
    prepared_low_sql_display_line: |facts, root, verdict| {
        facts.prepared_low_sql_display_line(root, verdict)
    },
    baseline_advisory_owners: |facts, verdict| facts.baseline_advisory_owners(verdict),
    collect_directive_sql_sites,
    low_statement_policy_supports: postgres::sql_identifier_syntax::statement_policy::supports,
    write_sql_paths: postgres::prepared::write_sql_paths,
    source_matcher: |config, rule| {
        let matcher = postgres::source_matcher(config, rule)?;
        Ok(Box::new(matcher))
    },
};

fn has_directive(sql: &str) -> bool {
    sql.contains("no-mistakes-disable-")
}

fn collect_directive_sql_sites(
    facts: &CheckFactMap,
    path: &Path,
    rule_id: &str,
    ordinal: usize,
    profiles: &[EmbeddedSqlOptions],
    sources: &SourceStore,
) -> Vec<DirectiveSqlSite> {
    use no_mistakes_core::codebase::check_facts::SqlFactContext as _;
    let mut sites = Vec::new();
    if let Some(file) = facts.ts.get(path) {
        let keys: Vec<ApplicationKey> = file
            .postgres()
            .sql_identifier_syntax
            .application_keys()
            .into_iter()
            .filter(|key| key.rule == rule_id && key.index == ordinal)
            .collect();
        for key in keys {
            if let Some(calls) = file.postgres().sql_identifier_syntax.calls_for(&key) {
                for call in calls {
                    match &call.input {
                        Input::Sql {
                            text,
                            positions,
                            source_span,
                            ..
                        } if has_directive(text) => {
                            let Some(source) = no_mistakes_core::codebase::rules::suppression::read_directive_source(
                                sources, path,
                            ) else {
                                continue;
                            };
                            sites.push(DirectiveSqlSite {
                                sql: text.clone(),
                                positions: positions.clone(),
                                base: byte_offset_to_line(&source, source_span.0 as usize),
                            });
                        }
                        Input::Recovered(proof) if !proof.nonexecuting => {
                            for sql in &proof.alternatives {
                                sites.push(DirectiveSqlSite {
                                    sql: sql.sql.clone(),
                                    positions: sql.positions.clone(),
                                    base: sql.line,
                                });
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
    }
    let context = facts.for_sql_application_with_advice(ordinal, None);
    for profile in profiles {
        let Ok(embedded) = context.embedded_sql(path, profile) else {
            continue;
        };
        for call in &embedded.calls {
            if !call.sql_text.as_deref().is_some_and(has_directive)
                && !call
                    .variants
                    .iter()
                    .any(|variant| has_directive(&variant.sql_text))
            {
                continue;
            }
            for call in call.statement_calls() {
                sites.push(DirectiveSqlSite {
                    sql: call.sql_text.as_deref().unwrap_or_default().to_string(),
                    positions: call.sql_source_positions.clone(),
                    base: match call.kind {
                        EmbeddedSqlKind::Inline => call.line,
                        _ => call.declaration_line.unwrap_or(call.line),
                    },
                });
            }
        }
    }
    sites
}

use super::production_dependency_declarations::required_import_fact_files;
use super::{finite_set_consistency, forbidden_lint_suppressions};
use crate::codebase::check_facts::{CheckFactMap, CheckFactPlan};
use crate::codebase::ts_source::SourceStore;
use crate::codebase::{analysis_session::AnalysisSession, rules::test_no_duplicate_bodies};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use std::path::{Path, PathBuf};
use std::sync::Arc;

mod collect;
pub(super) fn requires_shared_facts(config: &NoMistakesConfig) -> bool {
    use super::{
        rule_enabled, test_reliability, COMPLEXITY, CRAP, CSP_ALLOWED_ORIGINS, DUPLICATION,
        DYNAMODB_ACCESS_SAFETY, FORBIDDEN_LINT_SUPPRESSIONS, LINT_RULE_ENFORCEMENT,
        PRODUCTION_DEPENDENCY_DECLARATIONS, REACT_NO_NESTED_BUTTONS_AND_LINKS,
        REQUIRED_COMPANION_IMPORTS, VITEST_DEFAULT_EXCLUDES,
    };
    [
        FORBIDDEN_LINT_SUPPRESSIONS,
        super::INTEGRATION_TEST_NO_MOCKS,
        super::VITEST_PROJECT_MAPPING,
        LINT_RULE_ENFORCEMENT,
        REACT_NO_NESTED_BUTTONS_AND_LINKS,
        VITEST_DEFAULT_EXCLUDES,
        CSP_ALLOWED_ORIGINS,
        DYNAMODB_ACCESS_SAFETY,
        COMPLEXITY,
        CRAP,
        DUPLICATION,
        test_no_duplicate_bodies::RULE_ID,
        PRODUCTION_DEPENDENCY_DECLARATIONS,
        REQUIRED_COMPANION_IMPORTS,
    ]
    .iter()
    .chain(crate::codebase::postgres::PREPARED_EMBEDDED_SQL_RULE_IDS)
    .any(|rule_id| rule_enabled(config, rule_id))
        || test_reliability::configured(config)
        || migration_catalog_requested(config)
}

pub(super) fn migration_catalog_requested(config: &NoMistakesConfig) -> bool {
    use crate::codebase::postgres::{has_migration_scope, is_shape_rule};
    use crate::codebase::rules::catalog_rule::requests_replay;
    config.rules.iter().any(|rule| {
        rule.enabled
            && config.rule_has_effective_target(rule)
            && (requests_replay(&rule.rule) || is_shape_rule(&rule.rule))
            && has_migration_scope(config, rule)
    })
}

pub(super) fn prepare_call_site_facts(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &Arc<SourceStore>,
    session: Option<&AnalysisSession>,
) -> Result<Option<CheckFactMap>> {
    use crate::codebase::postgres::{configured_schema_catalog_paths, SCHEMA_CATALOG_RULE_IDS};
    let catalog_paths = configured_schema_catalog_paths(config, SCHEMA_CATALOG_RULE_IDS)?;
    let targets = sources.inventory().target_file_paths();
    let mut plan = CheckFactPlan {
        production_import_paths: required_import_fact_files(root, config, &targets)?,
        postgres_schema_catalog_paths: catalog_paths,
        ..Default::default()
    };
    plan.csharp_attribute_paths =
        forbidden_lint_suppressions::attribute_paths::selected(root, config, files)?;
    plan.lint_suppression_paths = forbidden_lint_suppressions::required_files(root, config, files)?;
    plan.postgres_explain_write_rollback_paths =
        super::postgres_explain_write_rollback::required_files(root, config, files, sources)?;
    let mut call_site_files = finite_set_consistency::configure_sources(root, config, &mut plan)?;
    plan.require_call_site_paths(&call_site_files);
    let test_imports = super::super::test_import_files(root, config, files)?;
    plan.imports |= !test_imports.is_empty();
    call_site_files.extend(test_imports);
    plan.vitest_default_exclude_paths =
        super::vitest_default_excludes::required_files(root, config, files)?;
    plan.csp_allowed_origins_paths =
        super::csp_allowed_origins::required_files(root, config, files)?;
    plan.dynamodb_access_safety_scans =
        super::dynamodb_access_safety::required_scans(root, config, files, sources)?;
    plan.complexity_paths = super::complexity::required_files(root, config, files, session)?;
    test_no_duplicate_bodies::TestBodySelection::prepare(root, config, files, sources)?
        .configure_plan(&mut plan);
    plan.nested_control_paths = super::nested_controls::required_files(config, files)?;
    plan.test_reliability_paths =
        super::test_reliability::required_files(root, config, files, sources)?;
    let reliability = plan.test_reliability_paths.values();
    plan.playwright_fixture_support = reliability.clone().any(|d| d.includes_playwright_tests());
    plan.test_reliability_project_lists = reliability.clone().any(|d| d.retry_config);
    let lock_inventory_helpers =
        crate::codebase::postgres::helper_call_site_files(root, config, &targets)?;
    plan.require_call_site_paths(&lock_inventory_helpers);
    super::required_companion_imports::configure_fact_plan(
        root, config, files, sources, &mut plan,
    )?;
    if !plan.production_import_paths.is_empty() {
        plan.graph.imports = true;
    }
    crate::codebase::postgres::configure_prepared_postgres_plan(root, config, &mut plan)?;
    if migration_catalog_requested(config) {
        crate::codebase::postgres::configure_catalog_supplement_plan(config, &mut plan, false)?;
    }
    crate::codebase::postgres::assign_prepared_embedded_sql_options(config, &mut plan)?;
    plan.embedded_sql = !plan.embedded_sql_options.is_empty();
    if !has_fact_demand(&plan) {
        return Ok(None);
    }
    let files = collect_fact_files(
        root,
        &plan,
        files,
        call_site_files,
        lock_inventory_helpers,
        sources,
    )?;
    let facts = collect::collect(root, files, plan, sources, session);
    Ok(Some(facts))
}

fn has_fact_demand(plan: &CheckFactPlan) -> bool {
    plan.imports
        || !plan.call_site_paths.is_empty()
        || !plan.lint_suppression_paths.is_empty()
        || !plan.vitest_default_exclude_paths.is_empty()
        || !plan.csp_allowed_origins_paths.is_empty()
        || !plan.dynamodb_access_safety_scans.is_empty()
        || !plan.complexity_paths.is_empty()
        || plan.test_body_selection.is_some()
        || !plan.nested_control_paths.is_empty()
        || !plan.test_reliability_paths.is_empty()
        || !plan.companion_import_plans.is_empty()
        || !plan.production_import_paths.is_empty()
        || !plan.postgres_schema_catalog_paths.is_empty()
        || !plan.postgres_explain_write_rollback_paths.is_empty()
        || plan.postgres_schema
        || plan.postgres_dml
        || plan.embedded_sql
}

fn collect_fact_files(
    root: &Path,
    plan: &CheckFactPlan,
    selected_files: &[PathBuf],
    mut files: Vec<PathBuf>,
    lock_inventory_helpers: Vec<PathBuf>,
    sources: &SourceStore,
) -> Result<Vec<PathBuf>> {
    files.extend(lock_inventory_helpers);
    files.extend(plan.lint_suppression_paths.iter().cloned());
    files.extend(plan.vitest_default_exclude_paths.iter().cloned());
    files.extend(plan.csp_allowed_origins_paths.iter().cloned());
    files.extend(plan.dynamodb_access_safety_scans.keys().cloned());
    files.extend(plan.complexity_paths.keys().cloned());
    files.extend(plan.test_body_paths.iter().cloned());
    files.extend(plan.nested_control_paths.iter().cloned());
    files.extend(plan.test_reliability_paths.keys().cloned());
    files.extend(plan.production_import_paths.iter().cloned());
    files.extend(plan.postgres_explain_write_rollback_paths.iter().cloned());
    if plan.postgres_schema || plan.postgres_dml {
        files.extend(crate::codebase::postgres::postgres_sql_paths(
            root,
            &sources.inventory().target_file_paths(),
            &crate::codebase::postgres::PostgresSchemaOptions {
                sql_include: plan.postgres_sql_include.clone(),
            },
        )?);
    }
    files.extend(crate::codebase::postgres::prepared::write_sql_paths(
        root,
        &sources.inventory().target_file_paths(),
        plan,
    ));
    if plan.embedded_sql {
        files.extend(
            sources
                .inventory()
                .target_file_paths()
                .into_iter()
                .filter(|path| crate::codebase::dependencies::extract::is_indexable(path)),
        );
        files.extend(
            selected_files
                .iter()
                .filter(|path| {
                    plan.embedded_sql_options.iter().any(|profile| {
                        crate::codebase::postgres::supports_non_ts_sql(path, profile)
                    })
                })
                .cloned(),
        );
    }
    files.sort();
    files.dedup();
    Ok(files)
}
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;

use super::rules::{FINITE_SET_CONSISTENCY, VITEST_CI_PATH_COVERAGE, VITEST_PROJECT_MAPPING};
use super::{next_config, Path, PathBuf, PreparedFilesystemRuleInputs, Result, RuleFinding};
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::rules::integration_test_no_mocks;
use crate::codebase::rules::vitest_project_catalog::record_unresolved_vitest_projects;
use crate::codebase::rules::PreparedVitestProjectCatalog;

#[doc(hidden)]
pub fn run_filesystem_rules_with_config_snapshot_catalog_sources_facts_suppression_and_session<
    'a,
>(
    root: &Path,
    config: &crate::config::v2::NoMistakesConfig,
    files: &[PathBuf],
    prepared: PreparedFilesystemRuleInputs<'a>,
    facts: Option<&crate::codebase::check_facts::CheckFactMap>,
    session: &'a AnalysisSession,
) -> Result<Vec<RuleFinding>> {
    let prepared = PreparedFilesystemRuleInputs {
        dependency_graph: None,
        session: Some(session),
        ..prepared
    };
    next_config::run(root, config, files, prepared, facts, true)
}

#[doc(hidden)]
pub fn register_demand(
    root: &Path,
    config: &crate::config::v2::NoMistakesConfig,
    consumer: &str,
    files: &[PathBuf],
    facts: Option<&crate::codebase::check_facts::CheckFactMap>,
    sources: &crate::codebase::ts_source::SourceStore,
    session: &AnalysisSession,
) -> Result<bool> {
    let demanded = super::source_demand::files(root, config, consumer, files, facts, sources)?;
    session.register_check_demand(consumer, demanded.iter().cloned());
    if let Some(facts) = facts {
        for file in &demanded {
            if let Some(message) = facts.ts.get(file).and_then(|facts| {
                crate::codebase::check_facts::sql_source_prerequisites::source_error(facts)
            }) {
                session.record_check_source_failure(file, message);
            }
        }
    }
    Ok(session.check_consumer_ready(consumer))
}

#[doc(hidden)]
pub fn run_filesystem_rules_with_config_snapshot_catalog_sources_facts_and_suppression(
    root: &Path,
    config: &crate::config::v2::NoMistakesConfig,
    files: &[PathBuf],
    prepared: PreparedFilesystemRuleInputs<'_>,
    facts: Option<&crate::codebase::check_facts::CheckFactMap>,
    defer_suppression: bool,
) -> Result<Vec<RuleFinding>> {
    next_config::run(root, config, files, prepared, facts, defer_suppression)
}

/// Tell the rules that need every Vitest project which configs were not read.
pub(super) fn report_unresolved_vitest(
    config: &crate::config::v2::NoMistakesConfig,
    consumer: &str,
    catalog: Option<&PreparedVitestProjectCatalog>,
    session: &AnalysisSession,
) {
    if consumer == integration_test_no_mocks::RULE_ID {
        if let Some(unread) = integration_test_no_mocks::unread_vitest_configs(config) {
            record_unresolved_vitest_projects(session, consumer, unread);
        }
        return;
    }
    let Some(catalog) = catalog else {
        return;
    };
    let applications = config.rule_applications(consumer);
    let option = |rule: &crate::config::v2::schema::RuleDef, name: &str| {
        rule.options.get(name).and_then(|value| value.as_bool())
    };
    let explicit_only = |rule| option(rule, "explicitProjectsOnly") == Some(true);
    let needs_projects = match consumer {
        VITEST_PROJECT_MAPPING => applications.into_iter().any(|rule| !explicit_only(rule)),
        VITEST_CI_PATH_COVERAGE => applications.into_iter().any(|rule| {
            !explicit_only(rule) && option(rule, "includeVitestProjectGlobs") != Some(false)
        }),
        _ => false,
    };
    if needs_projects {
        record_unresolved_vitest_projects(session, consumer, catalog.unresolved());
    }
}

pub(super) fn report_embedded_parse_failures(
    root: &Path,
    config: &crate::config::v2::NoMistakesConfig,
    files: &[PathBuf],
    failures: &[crate::codebase::postgres_analysis::EmbeddedSqlParseFailure],
    session: Option<&AnalysisSession>,
) -> Result<()> {
    use crate::codebase::check_outcome::{CheckFailure, CheckInputFailure};
    use crate::codebase::rules::selected_rule_files;
    for failure in failures {
        let rule = &failure.application;
        let path = &failure.path;
        if !super::rule_enabled(config, &rule.rule)
            || !files.contains(path)
            || selected_rule_files(root, config, rule, std::slice::from_ref(path))?.is_empty()
        {
            continue;
        }
        if let Some(session) = session {
            session.record_check_failure(CheckFailure {
                consumer: rule.rule.clone(),
                file: Some(path.clone()),
                property: None,
                message: failure.message.clone(),
            });
        } else {
            return Err(CheckInputFailure {
                file: Some(path.clone()),
                property: None,
                message: format!("{}: {}", rule.rule, failure.message),
            }
            .into());
        }
    }
    Ok(())
}

impl PreparedFilesystemRuleInputs<'_> {
    /// The advisory path runs outside the findings-only dispatcher. Register
    /// the same source dependencies before it consumes prepared declarations.
    #[doc(hidden)]
    pub fn register_finite_set_demand(
        &self,
        root: &Path,
        config: &crate::config::v2::NoMistakesConfig,
        facts: Option<&crate::codebase::check_facts::CheckFactMap>,
    ) -> Result<()> {
        if let Some(session) = self.session {
            session.capture_check_result(
                FINITE_SET_CONSISTENCY,
                register_demand(
                    root,
                    config,
                    FINITE_SET_CONSISTENCY,
                    &[],
                    facts,
                    &self.sources,
                    session,
                ),
            )?;
        }
        Ok(())
    }
}

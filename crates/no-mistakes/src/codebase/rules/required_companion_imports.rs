use crate::codebase::check_facts::CheckFactPlan;
pub use crate::codebase::check_facts::PreparedCompanionImportPlan;
use crate::codebase::dependencies::graph::TsFactLookup;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const RULE_ID: &str = "required-companion-imports";

impl PreparedCompanionImportPlan {
    #[doc(hidden)]
    pub fn matches(&self, root: &Path, config: &NoMistakesConfig) -> bool {
        self.matches_view(root, &companion_view(config))
    }
}

/// Config view for this rule: sibling rules never influence companion selection.
#[doc(hidden)]
pub fn companion_view(config: &NoMistakesConfig) -> NoMistakesConfig {
    let mut view = config.clone();
    view.rules.retain(|rule| rule.rule == RULE_ID);
    view.rule_execution_scope = None;
    view.missing_allow_audit_scope_incomplete = false;
    view
}

#[doc(hidden)]
pub fn configure_fact_plan(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    plan: &mut CheckFactPlan,
) -> Result<()> {
    if config.rule_applications(RULE_ID).is_empty() {
        return Ok(());
    }
    (super::rule_set::quality()
        .ts_graph
        .required_companion_imports_configure_fact_plan)(root, config, files, sources, plan)
}

#[doc(hidden)]
pub fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let sources = super::source_store_for_files(all_files);
    check_with_files_and_sources(root, config, all_files, &sources)
}

#[doc(hidden)]
pub fn check_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &Arc<SourceStore>,
) -> Result<Vec<RuleFinding>> {
    let mut plan = CheckFactPlan::default();
    configure_fact_plan(root, config, all_files, sources, &mut plan)?;
    let session =
        crate::codebase::analysis_session::AnalysisSession::new(crate::diagnostics::current());
    let facts = crate::codebase::check_facts::collect_check_facts_with_graph_files_playwright_sources_and_session(
        &session,
        root,
        (Vec::new(), Vec::new()),
        plan,
        None,
        Arc::clone(sources),
    );
    check_with_files_sources_and_facts(root, config, all_files, sources, Some(&facts))
}

#[doc(hidden)]
pub fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &Arc<SourceStore>,
    facts: Option<&dyn TsFactLookup>,
) -> Result<Vec<RuleFinding>> {
    let Some(facts) = facts else {
        return check_with_files_and_sources(root, config, all_files, sources);
    };
    if config.rule_applications(RULE_ID).is_empty() {
        return Ok(Vec::new());
    }
    let prepared = facts
        .companion_import_plans()
        .iter()
        .find(|plan| plan.matches(root, config))
        .ok_or_else(|| {
            anyhow::anyhow!("required-companion-imports requires its prepared companion selection")
        })?;
    (super::rule_set::quality()
        .ts_graph
        .required_companion_imports_findings)(prepared, facts, sources)
}

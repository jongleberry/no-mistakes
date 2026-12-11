use super::{NoMistakesConfig, Path, PathBuf, Result, SourceStore, RULE_ID};
use crate::codebase::check_facts::CheckFactPlan;
use crate::config::v2::schema::RuleDef;
use std::collections::BTreeSet;
use std::sync::Arc;

/// Selections in configuration order, with a separate union for token demand.
#[derive(Default)]
pub struct TestBodySelection {
    pub paths: Arc<BTreeSet<PathBuf>>,
    pub(super) applications: Vec<Vec<PathBuf>>,
}

impl TestBodySelection {
    pub fn prepare(
        root: &Path,
        config: &NoMistakesConfig,
        files: &[PathBuf],
        sources: &SourceStore,
    ) -> Result<Arc<Self>> {
        let applications = config
            .rule_applications(RULE_ID)
            .into_iter()
            .map(|rule| selected(root, config, rule, files, sources))
            .collect::<Result<Vec<_>>>()?;
        let paths = Arc::new(applications.iter().flatten().cloned().collect());
        Ok(Arc::new(Self { paths, applications }))
    }

    pub fn configure_plan(self: &Arc<Self>, plan: &mut CheckFactPlan) {
        plan.test_body_paths = Arc::clone(&self.paths);
        plan.test_body_selection = (!self.applications.is_empty()).then(|| Arc::clone(self));
    }
}

pub(super) fn selected(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    files: &[PathBuf],
    sources: &SourceStore,
) -> Result<Vec<PathBuf>> {
    anyhow::ensure!(
        !rule.include.is_empty(),
        "{RULE_ID} requires a rule-level include listing the test files to compare"
    );
    if let Some(observer) = sources.observer() {
        observer.increment("test_no_duplicate_bodies.selections", 1);
    }
    super::super::selected_rule_files_matching_with_sources(
        root,
        config,
        rule,
        files,
        sources,
        super::super::complexity::is_ts_source,
    )
}

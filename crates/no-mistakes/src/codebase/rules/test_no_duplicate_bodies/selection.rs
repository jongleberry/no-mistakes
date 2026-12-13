use super::{NoMistakesConfig, Path, PathBuf, Result, SourceStore, RULE_ID};
use crate::codebase::check_facts::CheckFactPlan;
use crate::config::v2::schema::{RuleDef, RuleScope, RuleTestTargets};
use std::collections::BTreeSet;
use std::sync::Arc;

/// Selections by configured application, with a separate union for token demand.
#[derive(Default)]
pub struct TestBodySelection {
    pub paths: Arc<BTreeSet<PathBuf>>,
    applications: Vec<ApplicationSelection>,
}

// analyzeProject resolves runtime analysis settings between preparation and
// dispatch. Only inputs to the file filter identify the reusable selection.
struct ApplicationSelection {
    include: Vec<String>,
    exclude: Vec<String>,
    projects: Vec<String>,
    tests: RuleTestTargets,
    scope: Option<RuleScope>,
    paths: Vec<PathBuf>,
}

impl ApplicationSelection {
    fn matches(&self, rule: &RuleDef) -> bool {
        self.include == rule.include
            && self.exclude == rule.exclude
            && self.projects == rule.projects
            && self.tests == rule.tests
            && self.scope == rule.scope
    }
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
            .map(|rule| {
                Ok(ApplicationSelection {
                    include: rule.include.clone(),
                    exclude: rule.exclude.clone(),
                    projects: rule.projects.clone(),
                    tests: rule.tests.clone(),
                    scope: rule.scope.clone(),
                    paths: selected(root, config, rule, files, sources)?,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        let paths = Arc::new(
            applications
                .iter()
                .flat_map(|application| &application.paths)
                .cloned()
                .collect(),
        );
        Ok(Arc::new(Self {
            paths,
            applications,
        }))
    }

    pub(super) fn paths_for(&self, rule: &RuleDef) -> Option<&[PathBuf]> {
        self.applications
            .iter()
            .find(|application| application.matches(rule))
            .map(|application| application.paths.as_slice())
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

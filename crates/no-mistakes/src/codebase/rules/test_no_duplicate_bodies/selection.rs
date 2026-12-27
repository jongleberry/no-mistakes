use super::{NoMistakesConfig, Path, PathBuf, Result, SourceStore, RULE_ID};
use crate::codebase::check_facts::CheckFactPlan;
use crate::codebase::ts_source::VisiblePathSnapshot;
use crate::config::v2::schema::{RuleDef, RuleScope, RuleTestTargets};
use std::collections::BTreeSet;
use std::sync::Arc;

/// Selections by configured application, with a separate union for token demand.
#[derive(Default)]
pub struct TestBodySelection {
    pub paths: Arc<BTreeSet<PathBuf>>,
    applications: Vec<ApplicationSelection>,
    pub(super) nested: BTreeSet<PathBuf>,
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

pub(in crate::codebase::rules) fn is_duplicate_body_source(path: &Path) -> bool {
    super::super::complexity::is_ts_source(path)
        || no_mistakes_rules_testing::test_no_duplicate_bodies::native::is_native_test_source(path)
}

impl TestBodySelection {
    pub fn prepare(
        root: &Path,
        config: &NoMistakesConfig,
        files: &[PathBuf],
        sources: &SourceStore,
    ) -> Result<Arc<Self>> {
        Self::build(root, config, files, sources, None)
    }

    pub fn prepare_for_snapshot(
        root: &Path,
        config: &NoMistakesConfig,
        files: &[PathBuf],
        sources: &SourceStore,
        snapshot: &VisiblePathSnapshot,
    ) -> Result<Arc<Self>> {
        let complete = snapshot.has_complete_request_inventory();
        Self::build(root, config, files, sources, complete.then_some(snapshot))
    }

    fn build(
        root: &Path,
        config: &NoMistakesConfig,
        files: &[PathBuf],
        sources: &SourceStore,
        snapshot: Option<&VisiblePathSnapshot>,
    ) -> Result<Arc<Self>> {
        let mut nested = BTreeSet::new();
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
                    paths: selected(
                        root,
                        config,
                        rule,
                        files,
                        sources,
                        snapshot.map(|view| (view, Purpose::Execute(&mut nested))),
                    )?,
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
            nested,
        }))
    }

    pub(in crate::codebase::rules) fn paths_for(&self, rule: &RuleDef) -> Option<&[PathBuf]> {
        self.applications
            .iter()
            .find(|application| application.matches(rule))
            .map(|application| application.paths.as_slice())
    }

    pub fn configure_plan(self: &Arc<Self>, plan: &mut CheckFactPlan) {
        // Oxc token collection only consumes JS/TS files; native files are parsed via syn/tree-sitter.
        plan.test_body_paths = Arc::new(
            self.paths
                .iter()
                .filter(|path| super::super::complexity::is_ts_source(path))
                .cloned()
                .collect(),
        );
        plan.test_body_selection = (!self.applications.is_empty()).then(|| Arc::clone(self));
    }
}

pub(in crate::codebase::rules) enum Purpose<'a> {
    Execute(&'a mut BTreeSet<PathBuf>),
    Audit,
}

pub(in crate::codebase::rules) fn validate_include(rule: &RuleDef) -> Result<()> {
    anyhow::ensure!(
        !rule.include.is_empty(),
        "{RULE_ID} requires a rule-level include listing the test files to compare"
    );
    Ok(())
}

pub(in crate::codebase::rules) fn selected(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    files: &[PathBuf],
    sources: &SourceStore,
    scope: Option<(&VisiblePathSnapshot, Purpose<'_>)>,
) -> Result<Vec<PathBuf>> {
    validate_include(rule)?;
    if let Some(observer) = sources.observer() {
        observer.increment("test_no_duplicate_bodies.selections", 1);
    }
    super::super::selected_files::select_with_scope(
        root,
        config,
        rule,
        files,
        sources,
        is_duplicate_body_source,
        |roots, in_scope, paths| {
            if let Some((snapshot, purpose)) = scope {
                literals::complete(root, rule, roots, in_scope, paths, snapshot, purpose)?;
            }
            Ok(())
        },
    )
    .map(|(files, _)| files)
}

mod literals;

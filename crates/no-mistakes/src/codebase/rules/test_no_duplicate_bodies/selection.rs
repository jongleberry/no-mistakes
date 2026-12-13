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
                        snapshot.map(|view| (view, &mut nested)),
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
    scope: Option<(&VisiblePathSnapshot, &mut BTreeSet<PathBuf>)>,
) -> Result<Vec<PathBuf>> {
    anyhow::ensure!(
        !rule.include.is_empty(),
        "{RULE_ID} requires a rule-level include listing the test files to compare"
    );
    if let Some(observer) = sources.observer() {
        observer.increment("test_no_duplicate_bodies.selections", 1);
    }
    super::super::selected_files::select_with_scope(
        root,
        config,
        rule,
        files,
        sources,
        super::super::complexity::is_ts_source,
        |roots, in_scope, paths| {
            if let Some((snapshot, nested)) = scope {
                // Gitlinks are visible only to the requesting application. Keep
                // them out of repository-wide filesystem and graph candidates.
                let mut extra = Vec::new();
                for project in roots {
                    snapshot.extend_nested_project_files(project, &mut extra);
                }
                extra.retain(|path| in_scope(path));
                if !extra.is_empty() {
                    nested.extend(extra.iter().cloned());
                    paths.extend(extra);
                    paths.sort();
                    paths.dedup();
                }
                validate_literals(root, rule, roots, in_scope, paths)?;
            }
            Ok(())
        },
    )
    .map(|(files, _)| files)
}

fn validate_literals(
    root: &Path,
    rule: &RuleDef,
    roots: &[PathBuf],
    in_scope: &dyn Fn(&Path) -> bool,
    paths: &[PathBuf],
) -> Result<()> {
    let mut selected = None;
    for literal in rule
        .include
        .iter()
        .filter(|s| super::super::allow_audit::is_literal_file(s))
    {
        // The same include can match relative to the request or any project.
        // One match suffices, even when several projects share the rule.
        let mut active = false;
        let present = std::iter::once(root)
            .chain(roots.iter().map(PathBuf::as_path))
            .any(|base| {
                let path = no_mistakes_invocation::RepoPath::resolve_os_path(base, literal);
                if !in_scope(&path) {
                    return false;
                }
                active = true;
                selected
                    .get_or_insert_with(|| super::PathMembership::new(paths))
                    .contains(&path)
            });
        anyhow::ensure!(
            !active || present,
            "{RULE_ID} include {literal:?} matches no visible test file. Update or remove the path, or use a glob if an empty match is intentional."
        );
    }
    Ok(())
}

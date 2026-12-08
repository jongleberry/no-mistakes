use crate::config::v2::schema::{NoMistakesConfig, ProjectType};
use crate::fx::{FxHashMap, PathSet};
use anyhow::Result;
use no_mistakes_rule_kernel::path_filter::{ProjectScope, RulePathFilter, RuleScope};
use std::path::Path;

pub(crate) struct ServerWarningProjects {
    projects: Vec<(String, bool, RulePathFilter)>,
}

impl ServerWarningProjects {
    pub(crate) fn new(root: &Path, config: &NoMistakesConfig) -> Result<Self> {
        let mut projects = Vec::new();
        for (name, project) in config
            .projects
            .iter()
            .filter(|(_, project)| project.type_ == Some(ProjectType::Server))
        {
            let scope = ProjectScope {
                name: name.as_str(),
                root: no_mistakes_invocation::RepoPath::resolve_os_path(
                    root,
                    project.root.as_deref().unwrap_or("."),
                ),
                include: &project.include,
                exclude: &project.exclude,
            };
            let filter = RulePathFilter::new(
                root,
                RuleScope {
                    id: "playwright-backend-unreachable",
                    include: &[],
                    exclude: &[],
                    repository: false,
                    allow_external_projects: true,
                },
                [scope],
            )?;
            projects.push((name.clone(), project.routes.is_empty(), filter));
        }
        Ok(Self { projects })
    }

    pub(crate) fn includes_change(
        &self,
        path: &Path,
        route_closures: Option<&FxHashMap<String, PathSet>>,
    ) -> bool {
        let mut matched_unscoped = false;
        let mut matched_route_project = false;
        let mut matched_route_closure = false;
        for (name, no_routes, filter) in &self.projects {
            if !filter.is_match(path) {
                continue;
            }
            if *no_routes {
                matched_unscoped = true;
                continue;
            }
            matched_route_project = true;
            let closure = route_closures.and_then(|closures| closures.get(name));
            if closure.is_none_or(|closure| closure.contains(path)) {
                matched_route_closure = true;
            }
        }
        matched_unscoped || (matched_route_project && matched_route_closure)
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "coverage_warnings_scope_tests.rs"]
mod tests;

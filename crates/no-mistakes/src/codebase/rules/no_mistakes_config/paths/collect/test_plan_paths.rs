use super::{frameworks, path_kind, push, push_matching, Field, Kind, Ref};
use crate::codebase::posix_path::normalize;
use crate::config::v2::{schema::TestPlanProjectDependency, NoMistakesConfig};
use no_mistakes_rule_kernel::paths::glob_in_directory;

pub(super) fn collect(config: &NoMistakesConfig, refs: &mut Vec<Ref>, origins: bool) {
    for (framework, plan) in frameworks(config) {
        let field = Field::new("testPlan", origins)
            .key(framework)
            .key("fullSuiteTriggers");
        for (project_name, dependency) in &plan.full_suite_triggers.projects {
            let root = config
                .projects
                .get(project_name)
                .and_then(|project| project.root.as_deref())
                .unwrap_or("");
            let project = field.key("projects").key(project_name);
            let (paths, authored) = match dependency {
                TestPlanProjectDependency::Patterns(paths) => (paths, project),
                TestPlanProjectDependency::Targeted(targeted) => {
                    (&targeted.paths, project.authored_key("paths"))
                }
                TestPlanProjectDependency::All(_) => continue,
            };
            for (index, path) in paths.iter().enumerate() {
                if let Some((kind, path, glob)) = project_relative(root, path) {
                    push_matching(refs, authored.index(index), kind, &path, glob);
                }
            }
        }
        for (index, trigger) in plan.full_suite_triggers.triggers.iter().enumerate() {
            for (path_index, path) in trigger.paths.iter().enumerate() {
                if !path.starts_with('!') {
                    push(
                        refs,
                        field
                            .key("triggers")
                            .index(index)
                            .key("paths")
                            .index(path_index),
                        path_kind(path),
                        path,
                    );
                }
            }
            for (test_index, test_path) in trigger.tests.iter().enumerate() {
                let trimmed = test_path.trim();
                if !trimmed.is_empty() && !trimmed.starts_with('!') {
                    let kind = if trimmed.contains(['*', '?', '{', '[']) {
                        Kind::Glob
                    } else {
                        Kind::File
                    };
                    push(
                        refs,
                        field
                            .key("triggers")
                            .index(index)
                            .key("tests")
                            .index(test_index),
                        kind,
                        trimmed,
                    );
                }
            }
        }
    }
}

fn project_relative(root: &str, value: &str) -> Option<(Kind, String, Option<String>)> {
    if value.trim().is_empty() || value.starts_with('!') {
        return None;
    }
    let root = root.trim().trim_matches('/');
    let value = value.trim().trim_start_matches("./");
    let kind = path_kind(value);
    if root.is_empty() || root == "." {
        return Some((kind, normalize(value), None));
    }
    let glob = (kind == Kind::Glob).then(|| normalize(&glob_in_directory(root, value)));
    Some((kind, normalize(&format!("{root}/{value}")), glob))
}

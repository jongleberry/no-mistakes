use super::ConfigProject;
use crate::codebase::swift::{SwiftFactMap, SwiftPackageFacts, SwiftTargetFacts};
use crate::codebase::ts_source::relative_slash_path;
use std::path::Path;

use super::super::{filters::compile_project_filter, literal_path_glob};

// Only project a policy onto its own manifest members. Keep rejected members
// scoped to the project so conventional fallback cannot undo the policy.
fn apply(
    root: &Path,
    facts: &SwiftFactMap,
    package: &SwiftPackageFacts,
    target: &SwiftTargetFacts,
    project: &mut ConfigProject,
    policy: ConfigProject,
) {
    let Ok(filter) = compile_project_filter(&policy) else {
        // Let the normal discovery error path report malformed patterns.
        project.include = policy.include;
        project.exclude = policy.exclude;
        return;
    };
    for file in &target.members {
        let rel = relative_slash_path(root, file);
        if !filter.is_match(&rel) {
            project.exclude.push(literal_path_glob(&rel));
        }
    }
    // A computed root can leave files without an owner. Explicit includes
    // can supply that missing membership only within the same package.
    if target.guessed_root {
        for (file, source) in &facts.files {
            if source.target.is_some() || !file.starts_with(&package.package_root) {
                continue;
            }
            let rel = relative_slash_path(root, file);
            if filter.includes(&rel) {
                project.include.push(literal_path_glob(&rel));
                if filter.excludes(&rel) {
                    project.exclude.push(literal_path_glob(&rel));
                }
            }
        }
    }
}

pub(super) fn configure(
    root: &Path,
    config: &super::NoMistakesConfig,
    facts: &SwiftFactMap,
    package: &SwiftPackageFacts,
    target: &SwiftTargetFacts,
    project: &mut ConfigProject,
) {
    let swift = &config.tests.swift;
    let Some(policy) = swift.projects.get(&target.name).and_then(|policy| {
        super::configured_swift_project(root, &target.name, policy, &swift.packages)
    }) else {
        return;
    };
    if policy.config == project.config {
        apply(root, facts, package, target, project, policy);
    }
}

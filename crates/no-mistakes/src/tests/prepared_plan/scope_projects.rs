// no-mistakes-disable-file test-correspondence: production module for the tests subcommand under src/tests/
use super::scope::extend_unique;
use crate::codebase::rules::path_filter::GlobMatcher;
use crate::codebase::rules::target_roots::target_project_root;
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::NoMistakesConfig;
use crate::fx::PathSet;
use crate::tests::{PlanInventoryProject, Warning};
use anyhow::Result;
use std::path::{Path, PathBuf};

pub(super) struct ProjectSeedOutput {
    pub(super) projects: Vec<PlanInventoryProject>,
    pub(super) warnings: Vec<Warning>,
    pub(super) added_count: usize,
}

pub(super) fn collect_project_seeds(
    root: &Path,
    config: &NoMistakesConfig,
    config_path: Option<&Path>,
    sources: &SourceStore,
    discovery_files: &[PathBuf],
    seen: &mut PathSet,
    seed_files: &mut Vec<PathBuf>,
) -> Result<ProjectSeedOutput> {
    let mut inferred = sources.inferred_roots_for_projects(root, config.projects.values());
    let mut projects = Vec::with_capacity(config.projects.len());
    let mut warnings = Vec::new();
    let mut added_count = 0usize;
    let config_file = config_path
        .map(|path| relative_slash_path(root, path))
        .unwrap_or_else(|| ".no-mistakes.yml".to_string());

    for (name, project) in &config.projects {
        let Some(raw_project_root) = target_project_root(root, project, &mut inferred) else {
            if !project.include.is_empty() {
                push_include_empty_warning(
                    &mut warnings,
                    name,
                    &project.include,
                    ".",
                    &config_file,
                );
            }
            projects.push(PlanInventoryProject {
                name: name.clone(),
                files: 0,
            });
            continue;
        };
        let project_root = normalize_path(&raw_project_root);
        let include = GlobMatcher::new(&project.include, &format!("project `{name}` include"))?;
        let exclude = GlobMatcher::new(&project.exclude, &format!("project `{name}` exclude"))?;
        let mut matched = Vec::new();
        for path in discovery_files {
            if !path.starts_with(&project_root) {
                continue;
            }
            let repo_rel = relative_slash_path(root, path);
            let project_rel = relative_slash_path(&project_root, path);
            let included =
                include.is_empty() || include.is_match(&repo_rel) || include.is_match(&project_rel);
            let excluded = !exclude.is_empty()
                && (exclude.is_match(&repo_rel) || exclude.is_match(&project_rel));
            if included && !excluded {
                matched.push(path.clone());
            }
        }
        let matched_count = matched.len();
        if !project.include.is_empty() && matched_count == 0 {
            let display_root = relative_slash_path(root, &project_root);
            let display_root = if display_root.is_empty() {
                "."
            } else {
                &display_root
            };
            push_include_empty_warning(
                &mut warnings,
                name,
                &project.include,
                display_root,
                &config_file,
            );
        }
        projects.push(PlanInventoryProject {
            name: name.clone(),
            files: matched_count,
        });
        added_count += extend_unique(seen, seed_files, matched);
    }

    Ok(ProjectSeedOutput {
        projects,
        warnings,
        added_count,
    })
}

fn push_include_empty_warning(
    warnings: &mut Vec<Warning>,
    name: &str,
    include: &[String],
    display_root: &str,
    config_file: &str,
) {
    warnings.push(Warning {
        r#type: "project-include-empty".to_string(),
        message: format!(
            "Project `{name}` matched no files with include {include:?} under `{display_root}`",
        ),
        file: config_file.to_string(),
        line: None,
    });
}

use crate::codebase::ts_resolver::normalize_path;
use crate::playwright::analysis::context::{
    DiscoveredTestFile, FileMatcher, TestProjectContext, TestProjectDiscovery,
};
use crate::playwright::config::Settings;
use crate::playwright::fsutil::{
    build_config_globset, build_globset, relative_string, slash_path, walk_files_from_snapshot,
    VisiblePathSnapshot,
};
use crate::playwright::{playwright_config, selectors::is_source_file};
use anyhow::Result;
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

#[doc(hidden)]
pub fn discover_test_files_from_visible(
    root: &Path,
    settings: &Settings,
    playwright: &playwright_config::PlaywrightConfig,
    snapshot: &VisiblePathSnapshot,
) -> Result<Vec<DiscoveredTestFile>> {
    let project_discovery = build_project_discovery(root, settings, playwright)?;
    let exclude = build_config_globset(&settings.test_exclude)?;
    if !settings.test_include.is_empty() {
        let include = build_config_globset(&settings.test_include)?;
        let all_contexts = test_project_contexts(&project_discovery);
        let mut files = Vec::new();
        for path in walk_files_from_snapshot(root, snapshot)
            .into_iter()
            .filter(|path| {
                let rel = relative_string(root, path);
                is_source_file(path) && include.is_match(&rel) && !exclude.is_match(&rel)
            })
        {
            let mut contexts = matching_project_contexts(root, &project_discovery, &path);
            if contexts.is_empty() {
                contexts = all_contexts.clone();
            }
            // YAML selected the file. Matchers only supply project settings here.
            for context in &mut contexts {
                context.uncertain = false;
            }
            contexts.sort();
            contexts.dedup();
            files.push(DiscoveredTestFile { path, contexts });
        }
        return Ok(files);
    }

    let mut files: BTreeMap<PathBuf, BTreeSet<TestProjectContext>> = BTreeMap::new();
    let mut projects_by_test_dir: HashMap<PathBuf, Vec<&TestProjectDiscovery>> = HashMap::new();

    for project_discovery in &project_discovery {
        if !project_discovery.test_dir.exists() {
            continue;
        }
        projects_by_test_dir
            .entry(project_discovery.test_dir.clone())
            .or_default()
            .push(project_discovery);
    }

    for (test_dir, projects) in projects_by_test_dir {
        for path in walk_files_from_snapshot(&test_dir, snapshot) {
            let rel_root = relative_string(root, &path);
            if !is_source_file(&path) || exclude.is_match(&rel_root) {
                continue;
            }
            let rel_test = relative_string(&test_dir, &path);
            let abs = slash_path(&path);
            let mut contexts_to_add = Vec::new();
            for project_discovery in &projects {
                if let Some(context) = project_discovery.selected(&rel_root, &rel_test, &abs) {
                    contexts_to_add.push(context);
                }
            }
            if !contexts_to_add.is_empty() {
                files.entry(path).or_default().extend(contexts_to_add);
            }
        }
    }

    Ok(files
        .into_iter()
        .flat_map(|(path, contexts)| group_selection(path, contexts.into_iter().collect()))
        .collect())
}

/// Whether a visible path can be a test file. It stops at the first one, and
/// also accepts the symlinks and build folders that discovery leaves out.
pub(crate) fn may_have_test_files(
    root: &Path,
    settings: &Settings,
    playwright: &playwright_config::PlaywrightConfig,
    snapshot: &VisiblePathSnapshot,
) -> Result<bool> {
    let include = build_config_globset(&settings.test_include)?;
    let exclude = build_config_globset(&settings.test_exclude)?;
    let any_path = |dir: &Path, matches: &(dyn Fn(&Path, &str) -> bool + Sync)| {
        let paths = snapshot.paths_for(dir);
        let dir = normalize_path(dir);
        paths.par_iter().any(|path| {
            let rel = relative_string(root, path);
            let inside = normalize_path(path).starts_with(&dir);
            inside && is_source_file(path) && matches(path, &rel) && !exclude.is_match(&rel)
        })
    };
    if !settings.test_include.is_empty() {
        return Ok(any_path(root, &|_, rel| include.is_match(rel)));
    }
    let projects = build_project_discovery(root, settings, playwright)?;
    Ok(projects.iter().any(|project| {
        any_path(&project.test_dir, &|path, rel| {
            let rel_test = relative_string(&project.test_dir, path);
            project
                .selected(rel, &rel_test, &slash_path(path))
                .is_some()
        })
    }))
}

// Keep base URLs and test-id attributes from uncertain projects out of proven edges.
fn group_selection(path: PathBuf, contexts: Vec<TestProjectContext>) -> Vec<DiscoveredTestFile> {
    let (possible, confirmed): (Vec<_>, Vec<_>) =
        contexts.into_iter().partition(|context| context.uncertain);
    [confirmed, possible]
        .into_iter()
        .filter(|group| !group.is_empty())
        .map(|contexts| DiscoveredTestFile {
            path: path.clone(),
            contexts,
        })
        .collect()
}

pub(crate) fn build_project_discovery(
    root: &Path,
    settings: &Settings,
    playwright: &playwright_config::PlaywrightConfig,
) -> Result<Vec<TestProjectDiscovery>> {
    let mut discovery = Vec::new();
    let override_attribute = settings.test_id_attribute_override.as_deref();
    for project in &playwright.projects {
        discovery.push(TestProjectDiscovery {
            context: super::context::test_project_context(
                project,
                override_attribute,
                &settings.selector_attributes,
            ),
            test_dir: project.test_dir(root),
            include: FileMatcher {
                globs: if project.pattern_options.test_match.warnings.is_empty() {
                    build_globset(&project.test_match)?
                } else {
                    crate::codebase::playwright_facts::paths::proof_globs(&project.test_match)?
                },
                regexes: project.pattern_options.test_match.regexes.clone(),
                unknown: !project.pattern_options.test_match.warnings.is_empty(),
            },
            ignore: FileMatcher {
                globs: build_globset(&project.test_ignore)?,
                regexes: project.pattern_options.test_ignore.regexes.clone(),
                unknown: !project.pattern_options.test_ignore.warnings.is_empty(),
            },
        });
    }
    Ok(discovery)
}

pub(crate) fn test_project_contexts(projects: &[TestProjectDiscovery]) -> Vec<TestProjectContext> {
    let mut contexts: Vec<TestProjectContext> = projects
        .iter()
        .map(|project| project.context.clone())
        .collect();
    contexts.sort();
    contexts.dedup();
    contexts
}

pub(crate) fn matching_project_contexts(
    root: &Path,
    projects: &[TestProjectDiscovery],
    path: &Path,
) -> Vec<TestProjectContext> {
    let rel_root = relative_string(root, path);
    let mut contexts = BTreeSet::new();
    for project in projects {
        if !path.starts_with(&project.test_dir) {
            continue;
        }

        let rel_test = relative_string(&project.test_dir, path);
        let abs = slash_path(path);
        if let Some(context) = project.selected(&rel_root, &rel_test, &abs) {
            contexts.insert(context);
        }
    }
    contexts.into_iter().collect()
}

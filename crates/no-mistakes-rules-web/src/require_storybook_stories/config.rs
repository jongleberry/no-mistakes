use super::types::{GlobMatcher, Options};
use anyhow::Result;
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_core::config::v2::schema::NoMistakesConfig;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

mod story_patterns;
pub(super) use story_patterns::{extract_storybook_story_patterns, project_relative_pattern};

pub fn authorize_configured_sources(
    root: &Path,
    config: &NoMistakesConfig,
    project_roots: &[PathBuf],
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
) {
    let Some(configs) = config.tests.storybook.configs.as_ref() else {
        return;
    };
    for config_path in configs.values() {
        for project_root in project_roots {
            let path = resolve_storybook_config_path(root, project_root, &config_path);
            if path.is_file() {
                // Explicit config paths may be ignored or outside the visible
                // inventory. SourceStore's bounded supplemental cache records
                // this exact request-authorized path without a second store.
                let _ = sources.read_path(&path);
            }
        }
    }
}

pub fn configured_story_files(
    root: &Path,
    files: &[PathBuf],
    config: &NoMistakesConfig,
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
) -> Result<BTreeSet<PathBuf>> {
    let mut matched = BTreeSet::new();
    for rule in config.rule_applications(super::RULE_ID) {
        let opts: Options = rule.try_rule_options()?;
        for name in &rule.projects {
            let Some(project) = config.projects.get(name) else {
                continue;
            };
            let project_root = project
                .root
                .as_deref()
                .map(|path| no_mistakes_core::config::resolve(root, Path::new(path)))
                .unwrap_or_else(|| root.to_path_buf());
            let project_root = normalize_path(&project_root);
            let patterns = effective_story_patterns(root, &project_root, config, &opts, sources);
            let stories = GlobMatcher::new(&patterns)?;
            for path in files {
                if path.starts_with(&project_root)
                    && stories.is_match(&relative_slash_path(&project_root, path))
                {
                    matched.insert(normalize_path(path));
                }
            }
        }
    }
    Ok(matched)
}

pub(super) fn effective_story_patterns(
    root: &Path,
    project_root: &Path,
    config: &NoMistakesConfig,
    opts: &Options,
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
) -> Vec<String> {
    if let Some(stories) = &opts.stories {
        return stories.clone();
    }
    let mut patterns = Vec::new();
    if let Some(configs) = config.tests.storybook.configs.as_ref() {
        for config_path in configs.values() {
            let config_path = resolve_storybook_config_path(root, project_root, &config_path);
            let Some(source) =
                no_mistakes_rule_kernel::source_access::read_language_source(sources, &config_path)
            else {
                continue;
            };
            let base = config_path.parent().unwrap_or(project_root);
            for story in extract_storybook_story_patterns(&source) {
                patterns.push(project_relative_pattern(project_root, base, &story));
            }
        }
    }
    if patterns.is_empty() {
        patterns.push("**/*.stories.{ts,tsx,js,jsx}".to_string());
    }
    patterns.sort();
    patterns.dedup();
    patterns
}

fn resolve_storybook_config_path(root: &Path, project_root: &Path, config_path: &str) -> PathBuf {
    let path = Path::new(config_path);
    if path.is_absolute() {
        return path.to_path_buf();
    }
    let from_project = no_mistakes_core::config::resolve(project_root, path);
    if from_project.exists() {
        from_project
    } else {
        no_mistakes_core::config::resolve(root, path)
    }
}

#[cfg(test)]
mod tests;

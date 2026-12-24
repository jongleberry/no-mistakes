use crate::codebase::dependencies::graph::authored_project_glob;
use crate::queue::extract::FileFacts;
use crate::queue::extract_model::LocalCheck;
use globset::{GlobBuilder, GlobSet};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Judge every queue glob against all visible files of the request, the list
/// that language queue analysis reads. The TypeScript source list and `--filter`
/// are narrower and would make a correct glob look empty.
pub(super) fn record_unmatched_globs(
    root: &Path,
    config: &crate::config::v2::NoMistakesConfig,
    session: &crate::codebase::analysis_session::AnalysisSession,
    facts: &mut HashMap<PathBuf, FileFacts>,
) {
    let configured = config
        .projects
        .values()
        .any(|project| !project.queues.enqueues.is_empty() || !project.queues.workers.is_empty());
    // Return before asking for the file list, so discovery does not start.
    if !configured {
        return;
    }
    let dataset = session.dataset(root);
    record_empty_globs(
        root,
        config,
        &dataset.sources_for(root),
        &dataset.paths_for(root),
        facts,
    );
}

pub(super) fn record_empty_globs(
    root: &Path,
    config: &crate::config::v2::NoMistakesConfig,
    sources: &crate::codebase::ts_source::SourceStore,
    files: &[PathBuf],
    facts: &mut HashMap<PathBuf, FileFacts>,
) {
    let relative = files
        .iter()
        .filter_map(|path| path.strip_prefix(root).ok().map(Path::to_path_buf))
        .collect::<Vec<_>>();
    for (name, project) in &config.projects {
        for (field, globs) in [
            ("enqueues", &project.queues.enqueues),
            ("workers", &project.queues.workers),
        ] {
            for (index, configured) in globs.iter().enumerate() {
                let glob = prefixed_one(&project.root, configured);
                if !glob_matches(&glob, &relative) {
                    let key = crate::config::source_locations::ConfigPath::default()
                        .key("projects")
                        .key(name)
                        .key("queues")
                        .key(field)
                        .index(index);
                    let shown = authored_project_glob(project.root.as_deref(), configured);
                    record_empty_glob(root, config, sources, &key, &shown, facts);
                }
            }
        }
    }
}

/// Every configured producer and worker glob, relative to the repository root.
pub(super) fn topology_globs(config: &crate::config::v2::NoMistakesConfig) -> Option<GlobSet> {
    let mut configured = false;
    let mut set = GlobSet::builder();
    for project in config.projects.values() {
        for glob in project
            .queues
            .enqueues
            .iter()
            .chain(&project.queues.workers)
        {
            configured = true;
            let glob = prefixed_one(&project.root, glob);
            let glob = GlobBuilder::new(&glob).literal_separator(false).build();
            glob.into_iter().for_each(|glob| {
                set.add(glob);
            });
        }
    }
    configured.then(|| set.build().unwrap_or_default())
}

fn record_empty_glob(
    root: &Path,
    config: &crate::config::v2::NoMistakesConfig,
    sources: &crate::codebase::ts_source::SourceStore,
    key: &crate::config::source_locations::ConfigPath,
    glob: &str,
    facts: &mut HashMap<PathBuf, FileFacts>,
) {
    let (path, local) = config
        .config_provenance
        .origin(key)
        .map(|(path, local)| (path.to_path_buf(), Some(local)))
        .unwrap_or_else(|| {
            (
                config.loaded_config_path.0.clone().unwrap_or_else(|| {
                    no_mistakes_invocation::RepoPath::resolve_os_path(root, ".no-mistakes.yml")
                }),
                None,
            )
        });
    let line = local
        .and_then(|local| sources.config_locations(&path)?.line(&local))
        .unwrap_or(1);
    facts.entry(path).or_default().checks.push(LocalCheck {
        line,
        kind: "empty-glob".to_string(),
        job: None,
        message: format!("queue glob '{glob}' matches no files"),
    });
}

fn prefixed_one(root: &Option<String>, glob: &str) -> String {
    crate::codebase::dependencies::graph::prefix_project_globs(root.as_deref(), &[glob.to_string()])
        .remove(0)
}

fn glob_matches(glob: &str, files: &[PathBuf]) -> bool {
    let Ok(glob) = GlobBuilder::new(glob).literal_separator(false).build() else {
        return true;
    };
    let set = GlobSet::builder().add(glob).build();
    let Ok(set) = set else {
        return true;
    };
    files.iter().any(|path| set.is_match(path))
}

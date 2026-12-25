use crate::codebase::dependencies::graph::authored_project_glob;
use crate::config::v2::NoMistakesConfig;
use crate::queue::extract::FileFacts;
use crate::queue::extract_model::LocalCheck;
use globset::{GlobBuilder, GlobSet};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// What a glob without a file means for a command that reads queue edges.
pub(crate) const UNMATCHED_GLOB_EFFECT: &str =
    "Queue edges can be missing or too many until the glob is corrected.";

const REMEDY: &str = "A glob selects files, not folders: write 'src/**' for all files in 'src', or [] for a side without files";

/// A configured queue glob that selects no visible file.
pub(crate) struct UnmatchedGlob {
    pub(crate) file: PathBuf,
    pub(crate) line: usize,
    pub(crate) message: String,
}

/// Whether a project has a queue glob, which opts into every queue finding. An
/// empty list has none.
pub(crate) fn configured(config: &NoMistakesConfig) -> bool {
    config.projects.values().any(|project| {
        !project.queues.enqueue_globs().is_empty() || !project.queues.worker_globs().is_empty()
    })
}

/// Judge every queue glob against all visible files of the request, the list
/// that language queue analysis reads. The TypeScript source list and `--filter`
/// are narrower and would make a correct glob look empty.
pub(super) fn record_unmatched_globs(
    root: &Path,
    config: &NoMistakesConfig,
    session: &crate::codebase::analysis_session::AnalysisSession,
    facts: &mut HashMap<PathBuf, FileFacts>,
) {
    // Return before asking for the file list, so discovery does not start.
    if !configured(config) {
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
    config: &NoMistakesConfig,
    sources: &crate::codebase::ts_source::SourceStore,
    files: &[PathBuf],
    facts: &mut HashMap<PathBuf, FileFacts>,
) {
    for glob in unmatched_globs(root, config, sources, files) {
        facts.entry(glob.file).or_default().checks.push(LocalCheck {
            line: glob.line,
            kind: "empty-glob".to_string(),
            job: None,
            message: glob.message,
        });
    }
}

/// Every configured queue glob that selects none of `files`, in config order.
pub(crate) fn unmatched_globs(
    root: &Path,
    config: &NoMistakesConfig,
    sources: &crate::codebase::ts_source::SourceStore,
    files: &[PathBuf],
) -> Vec<UnmatchedGlob> {
    let mut unmatched = Vec::new();
    if !configured(config) {
        return unmatched;
    }
    let relative = files
        .iter()
        .filter_map(|path| path.strip_prefix(root).ok())
        .collect::<Vec<_>>();
    for (name, project) in &config.projects {
        for (field, globs) in [
            ("enqueues", project.queues.enqueue_globs()),
            ("workers", project.queues.worker_globs()),
        ] {
            for (index, configured) in globs.iter().enumerate() {
                if glob_matches(&prefixed_one(&project.root, configured), &relative) {
                    continue;
                }
                let key = crate::config::source_locations::ConfigPath::default()
                    .key("projects")
                    .key(name)
                    .key("queues")
                    .key(field)
                    .index(index);
                let (file, line) = authored_at(root, config, sources, &key);
                let shown = authored_project_glob(project.root.as_deref(), configured);
                unmatched.push(UnmatchedGlob {
                    file,
                    line,
                    message: format!("queue glob '{shown}' matches no files. {REMEDY}"),
                });
            }
        }
    }
    unmatched
}

fn authored_at(
    root: &Path,
    config: &NoMistakesConfig,
    sources: &crate::codebase::ts_source::SourceStore,
    key: &crate::config::source_locations::ConfigPath,
) -> (PathBuf, usize) {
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
    (path, line)
}

fn prefixed_one(root: &Option<String>, glob: &str) -> String {
    crate::codebase::dependencies::graph::prefix_project_globs(root.as_deref(), &[glob.to_string()])
        .remove(0)
}

fn glob_matches(glob: &str, files: &[&Path]) -> bool {
    let Ok(glob) = GlobBuilder::new(glob).literal_separator(false).build() else {
        return true;
    };
    let set = GlobSet::builder().add(glob).build();
    let Ok(set) = set else {
        return true;
    };
    files.iter().any(|path| set.is_match(path))
}

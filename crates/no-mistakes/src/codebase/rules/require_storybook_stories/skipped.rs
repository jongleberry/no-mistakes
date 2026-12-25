//! Folders that `check` leaves unread although they hold matching stories.
use super::types::{Component, GlobMatcher};
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::{is_skipped_dir, relative_slash_path, SourceStore};
use no_mistakes_invocation::RepoPath;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

/// Each skipped folder with the `skipDirectories` entry that skips it. A folder
/// without an entry has a name that every run skips.
pub(super) struct SkippedStories(BTreeMap<String, Option<String>>);

impl SkippedStories {
    /// The request inventory lists skipped files too, so this reads nothing from
    /// disk. A folder that a rule keeps in scope has its files in `shared`.
    pub(super) fn find(
        (root, project_root): (&Path, &Path),
        skip_directories: &[String],
        stories: &GlobMatcher,
        shared: &CheckFactMap,
        sources: &SourceStore,
    ) -> Self {
        let inventory = sources.inventory();
        let mut candidates = inventory
            .as_paths()
            .iter()
            .filter(|path| path.starts_with(project_root))
            .filter(|path| stories.is_match(&relative_slash_path(project_root, path)))
            .filter_map(|path| {
                let folder = skipped_folder(root, project_root, skip_directories, path)?;
                let kind = inventory.classification_for_path(path)?;
                kind.target_is_file().then_some((path, folder))
            })
            .peekable();
        if candidates.peek().is_none() {
            return Self(BTreeMap::new());
        }
        let checked: HashSet<PathBuf> = shared
            .files()
            .iter()
            .map(|path| normalize_path(path))
            .collect();
        Self(
            candidates
                .filter(|(path, _)| !checked.contains(*path))
                .map(|(_, folder)| folder)
                .collect(),
        )
    }

    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(super) fn unanalyzable(&self, component: Component) -> RuleFinding {
        let folders = self
            .0
            .iter()
            .map(|(folder, entry)| match entry {
                Some(entry) => {
                    format!("`{folder}` (`filesystem.skipDirectories` entry `{entry}`)")
                }
                None => format!("`{folder}` (a folder name that is skipped by default)"),
            })
            .collect::<Vec<_>>()
            .join(", ");
        let fix = if self.0.values().any(Option::is_some) {
            "Remove or narrow the entry, move"
        } else {
            "Move"
        };
        RuleFinding {
            causes: Vec::new(),
            rule: super::RULE_ID.to_string(),
            file: component.repo_file,
            line: component.line,
            message: format!(
                "Storybook coverage of `{}` is unknown because no story that was read covers it, and files that match the story patterns are in skipped folders: {folders}. {fix} the stories to a folder that is read, limit the story patterns to folders that are read, or add a documented component exemption.",
                component.export_name
            ),
            import: None,
            target: Some("unanalyzable".to_string()),
            uncovered_lines: Vec::new(),
        }
    }
}

/// Name the outermost folder that hides `path`. Folders below the project come
/// first: a project inside a skipped folder is in scope, so that folder did not
/// hide the story unless nothing below the project does.
fn skipped_folder(
    root: &Path,
    project_root: &Path,
    skip_directories: &[String],
    path: &Path,
) -> Option<(String, Option<String>)> {
    let relative = RepoPath::from_relative_os_path(path.strip_prefix(root).ok()?).ok()?;
    let segments: Vec<&str> = relative.as_str().split('/').collect();
    let project_depth = project_root
        .strip_prefix(root)
        .map_or(0, |project| project.components().count());
    (project_depth + 1..segments.len())
        .chain(1..=project_depth)
        .find_map(|depth| {
            let folder = segments[..depth].join("/");
            let name = segments[depth - 1];
            let entry = skip_directories.iter().find(|entry| {
                RepoPath::parse(entry)
                    .is_ok_and(|entry| entry.as_str() == name || entry.as_str() == folder)
            });
            (entry.is_some() || is_skipped_dir(name)).then(|| (folder, entry.cloned()))
        })
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;

use super::LinkedInputs;
use crate::fx::FxHashSet;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};

impl LinkedInputs {
    pub(crate) fn directory_aliases(&self, path: &Path) -> Vec<PathBuf> {
        if self.directory_links.is_empty()
            || !self.links.iter().any(|(link, target)| {
                self.directory_links.contains(link) && path.starts_with(target)
            })
        {
            return Vec::new();
        }
        self.aliases_with(path, &self.sorted_directories())
    }

    pub(crate) fn aliases_for_files<'a>(
        &'a self,
        files: &'a [PathBuf],
    ) -> impl Iterator<Item = PathBuf> + 'a {
        // Wildcard testpaths walk the entire inventory. Only the traversal
        // state depends on the file, so keep one ordered view of the links.
        let directories = self.sorted_directories();
        files
            .iter()
            .flat_map(move |file| self.aliases_with(file, &directories))
    }

    pub(in super::super) fn aliases_with(
        &self,
        path: &Path,
        directories: &[(&PathBuf, &PathBuf)],
    ) -> Vec<PathBuf> {
        let classifier_segment = |below: &Path| {
            below
                .components()
                .find_map(|part| match part.as_os_str().to_str() {
                    Some("testdata") => Some("testdata"),
                    Some("fixtures") => Some("fixtures"),
                    Some("test-cases") => Some("test-cases"),
                    Some("src") => Some("src"),
                    _ => None,
                })
        };
        let mut queue = VecDeque::from([path.to_path_buf()]);
        let mut visited = FxHashSet::default();
        let mut aliases = Vec::new();
        while let Some(current) = queue.pop_front() {
            for &(link, target) in directories {
                let Ok(rest) = current.strip_prefix(target) else {
                    continue;
                };
                let alias = link.join(rest);
                if crate::codebase::ts_source::is_under_configured_skip_directories(
                    &self.root, &alias, &self.skip,
                ) {
                    continue;
                }
                if !self.project_targets(&alias).iter().any(|t| t == path) {
                    continue;
                }
                let state = (link.as_path(), classifier_segment(rest));
                if visited.insert(state) {
                    aliases.push(alias.clone());
                    queue.push_back(alias);
                }
            }
        }
        aliases.sort();
        aliases.dedup();
        aliases
    }
}

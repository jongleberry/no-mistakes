use super::super::RULE_ID;
use crate::codebase::rules::{include_reopen::include_reopened_roots, target_roots};
use crate::codebase::ts_source::SkipDirMatcher;
use crate::config::v2::NoMistakesConfig;
use std::path::{Path, PathBuf};

/// Which dependencies `filesystem.skipDirectories` takes out of reachability.
pub(in super::super) struct DependencySkip {
    matcher: SkipDirMatcher,
    preserved: Vec<(PathBuf, SkipDirMatcher)>,
}

impl DependencySkip {
    pub(in super::super) fn new(root: &Path, config: &NoMistakesConfig, files: &[PathBuf]) -> Self {
        let skip = &config.filesystem.skip_directories;
        let matcher = SkipDirMatcher::from_slice(skip);
        let mut preserved_roots = Vec::new();
        for application in config.rule_applications(RULE_ID) {
            let targets = target_roots(root, config, application);
            preserved_roots.extend(include_reopened_roots(
                root,
                skip,
                &application.include,
                &targets,
                files,
            ));
            // A project below a skipped folder name stays reachable. A project
            // that an entry names from the repository root does not.
            preserved_roots.extend(targets.into_iter().filter(|target| {
                target
                    .strip_prefix(root)
                    .is_ok_and(|relative| !skip.iter().any(|entry| relative.starts_with(entry)))
            }));
        }
        preserved_roots.sort();
        preserved_roots.dedup();
        let preserved = preserved_roots
            .into_iter()
            .map(|preserved| {
                let anchored = matcher.anchored_at(root, &preserved);
                (preserved, anchored)
            })
            .collect();
        Self { matcher, preserved }
    }

    pub(super) fn skips(&self, root: &Path, file: &Path) -> bool {
        self.matcher.matches(root, file, true)
            && !self.preserved.iter().any(|(preserved, matcher)| {
                file.starts_with(preserved) && !matcher.matches(preserved, file, true)
            })
    }
}

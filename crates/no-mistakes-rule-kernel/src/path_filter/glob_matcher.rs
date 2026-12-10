use anyhow::Result;
use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
use no_mistakes_invocation::RepoPath;
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub struct GlobMatcher {
    globset: Option<GlobSet>,
    directories: Option<Box<DirectoryPatterns>>,
}

impl GlobMatcher {
    pub fn new(patterns: &[String], context: &str) -> Result<Self> {
        Self::new_with_directories(patterns, context, false)
    }

    pub(super) fn new_with_directories(
        patterns: &[String],
        context: &str,
        track_directories: bool,
    ) -> Result<Self> {
        let mut builder = GlobSetBuilder::new();
        let mut count = 0usize;
        for pattern in patterns {
            let normalized = pattern.trim_start_matches("./");
            let glob_result = GlobBuilder::new(normalized)
                .literal_separator(false)
                .build();
            let glob = match glob_result {
                Ok(glob) => glob,
                Err(error) => {
                    return Err(anyhow::Error::new(error)
                        .context(format!("{context} contains invalid glob `{pattern}`")));
                }
            };
            builder.add(glob);
            count += 1;
        }
        let globset = if count == 0 {
            None
        } else {
            let result = builder.build();
            let globset = match result {
                Ok(globset) => globset,
                Err(error) => {
                    return Err(anyhow::Error::new(error)
                        .context(format!("failed to build {context} glob set")));
                }
            };
            Some(globset)
        };
        let directories = track_directories.then(|| Box::new(DirectoryPatterns::new(patterns)));
        Ok(Self {
            globset,
            directories,
        })
    }

    pub fn is_empty(&self) -> bool {
        self.globset.is_none()
    }

    pub fn is_match(&self, rel: &str) -> bool {
        self.globset
            .as_ref()
            .is_some_and(|globset| globset.is_match(rel))
    }
}

#[derive(Debug, Default)]
struct DirectoryPatterns {
    prefixes: Vec<(PathBuf, String)>,
    subtrees: Vec<PathBuf>,
}

impl DirectoryPatterns {
    fn new(patterns: &[String]) -> Self {
        let mut result = Self::default();
        for pattern in patterns {
            let pattern = pattern.trim_start_matches("./");
            if let Some((literal, _)) = split_at_metacharacter(pattern) {
                let (parent, partial) = literal.rsplit_once('/').unwrap_or(("", literal));
                result
                    .prefixes
                    .push((PathBuf::from(parent), partial.to_owned()));
            } else {
                result
                    .prefixes
                    .push((PathBuf::from(pattern), String::new()));
            }
            if pattern == "**" {
                result.subtrees.push(PathBuf::new());
            } else if let Some(root) = pattern.strip_suffix("/**") {
                if split_at_metacharacter(root).is_none()
                    && root.split('/').all(|part| !matches!(part, "" | "." | ".."))
                {
                    result.subtrees.push(PathBuf::from(root));
                }
            }
        }
        result
    }
}

// The first metacharacter can match across separators, but everything before it is literal.
fn split_at_metacharacter(pattern: &str) -> Option<(&str, &str)> {
    pattern
        .find(['*', '?', '[', '{', '\\'])
        .map(|index| pattern.split_at(index))
}

impl GlobMatcher {
    pub(super) fn may_match_below(&self, directory: &str) -> bool {
        let dir = Path::new(directory);
        self.directories.as_deref().is_none_or(|patterns| {
            patterns.prefixes.is_empty()
                || patterns.prefixes.iter().any(|(parent, partial)| {
                    parent.starts_with(dir)
                        || dir.strip_prefix(parent).is_ok_and(|rest| {
                            rest.components().next().is_some_and(|component| {
                                RepoPath::slash_os_display(Path::new(component.as_os_str()))
                                    .starts_with(partial)
                            })
                        })
                })
        })
    }

    pub(super) fn excludes_subtree(&self, directory: &str) -> bool {
        let dir = Path::new(directory);
        self.directories
            .as_deref()
            .is_some_and(|patterns| patterns.subtrees.iter().any(|root| dir.starts_with(root)))
    }
}

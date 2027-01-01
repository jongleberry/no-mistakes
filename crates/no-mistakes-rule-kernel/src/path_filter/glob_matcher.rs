use anyhow::Result;
use globset::{Glob, GlobBuilder, GlobSet, GlobSetBuilder};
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
        let mut directories = track_directories.then(Box::<DirectoryPatterns>::default);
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
            if let Some(directories) = &mut directories {
                directories.add(normalized, &glob);
            }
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

    pub(super) fn is_match_candidate(&self, candidate: &globset::Candidate<'_>) -> bool {
        self.globset
            .as_ref()
            .is_some_and(|globset| globset.is_match_candidate(candidate))
    }
}

#[derive(Debug, Default)]
struct DirectoryPatterns {
    prefixes: Vec<(PathBuf, String)>,
    subtrees: Vec<PathBuf>,
}

impl DirectoryPatterns {
    fn add(&mut self, pattern: &str, glob: &Glob) {
        if pattern.contains('{') {
            self.add_alternate_prefixes(glob);
        } else if let Some((literal, _)) = split_at_metacharacter(pattern) {
            self.add_prefix(literal);
        } else {
            self.prefixes.push((PathBuf::from(pattern), String::new()));
        }
        if pattern == "**" {
            self.subtrees.push(PathBuf::new());
        } else if let Some(root) = pattern.strip_suffix("/**") {
            if split_at_metacharacter(root).is_none()
                && root.split('/').all(|part| !matches!(part, "" | "." | ".."))
            {
                self.subtrees.push(PathBuf::from(root));
            }
        }
    }

    fn add_prefix(&mut self, literal: &str) {
        let (parent, partial) = literal.rsplit_once('/').unwrap_or(("", literal));
        self.prefixes
            .push((PathBuf::from(parent), partial.to_owned()));
    }

    fn add_alternate_prefixes(&mut self, glob: &Glob) {
        // Extract from globset's regex so braces in classes and escaped braces stay literal.
        let parsed = regex_syntax::ParserBuilder::new()
            .utf8(false)
            .build()
            .parse(glob.regex());
        let prefixes = parsed
            .ok()
            .map(|hir| regex_syntax::hir::literal::Extractor::new().extract(&hir));
        if let Some(literals) = prefixes.as_ref().and_then(|sequence| sequence.literals()) {
            for literal in literals {
                // Keep the directory in scope if the extractor stopped mid-character.
                self.add_prefix(std::str::from_utf8(literal.as_bytes()).unwrap_or(""));
            }
        } else {
            self.add_prefix("");
        }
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

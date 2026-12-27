use super::{NamedProjects, NoMistakesConfig, Ownership, ProjectFiles};
use crate::codebase::playwright_facts::test_patterns::{PatternOptions, Patterns};
use crate::codebase::testing_analysis::integration::PlaywrightSelection;
use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
use no_mistakes_ts_facts::glob_braces::{expand_braces, has_extglob};
use std::path::{Path, PathBuf};

pub(super) struct Index {
    unknown: bool,
    projects: Vec<Project>,
}

struct Project {
    directory: Option<PathBuf>,
    patterns: PatternOptions,
    include: Matcher,
    exclude: Matcher,
}

impl Index {
    pub(super) fn new(selection: PlaywrightSelection, config: &NoMistakesConfig) -> Self {
        let mut unknown = selection.unknown;
        let mut projects = Vec::new();
        for project in selection.projects {
            // Explicit policies replace a named runner project.
            if project
                .name
                .as_ref()
                .and_then(|name| config.tests.playwright.projects.get(name))
                .is_some_and(|policy| !policy.include.is_empty())
            {
                continue;
            }
            let patterns = project.patterns;
            let (Ok(include), Ok(exclude)) =
                (globs(&patterns.test_match), globs(&patterns.test_ignore))
            else {
                unknown = true;
                continue;
            };
            projects.push(Project {
                directory: project.directory,
                patterns,
                include,
                exclude,
            });
        }
        Self { unknown, projects }
    }
}

struct Matcher {
    known: GlobSet,
    uncertain: bool,
}

fn globs(patterns: &Patterns) -> anyhow::Result<Matcher> {
    let mut builder = GlobSetBuilder::new();
    let mut uncertain = !patterns.warnings.is_empty();
    for glob in &patterns.globs {
        // globset treats minimatch extglobs and brace ranges as literal
        // text. Keep supported alternatives without trusting this pattern.
        if has_extglob(glob) || (glob.contains('{') && expand_braces(glob).is_err()) {
            uncertain = true;
            continue;
        }
        // Playwright matches string patterns against the full path. Neither
        // case folding nor the implicit prefix applies to the testDir itself.
        let glob = if glob.starts_with("**/") {
            glob.clone()
        } else {
            format!("**/{glob}")
        };
        builder.add(
            GlobBuilder::new(&glob)
                .literal_separator(true)
                .case_insensitive(true)
                .build()?,
        );
    }
    Ok(Matcher {
        known: builder.build()?,
        uncertain,
    })
}

impl NamedProjects {
    pub(crate) fn ownership(&self, path: &Path, rel: &str) -> Ownership {
        if self.projects.iter().any(|(_, files)| {
            matches!(files, ProjectFiles::Filter {filter, explicit: true} if filter.is_match(rel))
        }) {
            return Ownership::Confirmed;
        }
        let mut possible = self.ownership.unknown;
        let absolute = no_mistakes_invocation::RepoPath::slash_os_display(path);
        for project in &self.ownership.projects {
            let patterns = &project.patterns;
            let Some(dir) = &project.directory else {
                possible |= patterns.may_match(path);
                continue;
            };
            if !path.starts_with(dir)
                || project.exclude.known.is_match(&absolute)
                || patterns.test_ignore.regex_matches(path)
            {
                continue;
            }
            if project.include.known.is_match(&absolute) || patterns.test_match.regex_matches(path)
            {
                if !project.exclude.uncertain {
                    return Ownership::Confirmed;
                }
                possible = true;
            } else {
                possible |= project.include.uncertain;
            }
        }
        if possible {
            Ownership::Possible
        } else {
            Ownership::Excluded
        }
    }
}

use anyhow::Result;
use std::path::{Path, PathBuf};

use crate::codebase::ts_resolver::normalize_path;
use crate::config::v2::schema::{NoMistakesConfig, RuleDef};
use no_mistakes_rule_kernel::path_filter::{self as kernel, ProjectScope, RuleScope};

mod findings;
mod markdown;
#[doc(hidden)]
pub use findings::filter_findings;
#[doc(hidden)]
pub use kernel::GlobMatcher;
#[doc(hidden)]
pub use markdown::filter_markdown_rule_files;

pub fn retain_scoped(
    root: &Path,
    label: &str,
    include: &[String],
    exclude: &[String],
    paths: &mut Vec<PathBuf>,
) -> Result<()> {
    let include = GlobMatcher::new(include, &format!("{label} include"))?;
    let exclude = GlobMatcher::new(exclude, &format!("{label} exclude"))?;
    paths.retain(|path| {
        let rel = crate::codebase::ts_source::relative_slash_path_cow(root, path);
        (include.is_empty() || include.is_match(rel.as_ref()))
            && (exclude.is_empty() || !exclude.is_match(rel.as_ref()))
    });
    Ok(())
}

#[doc(hidden)]
pub fn filter_rule_files(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    files: &[PathBuf],
) -> Result<Vec<PathBuf>> {
    let filter = RulePathFilter::new(root, config, rule)?;
    Ok(files
        .iter()
        .filter(|path| filter.is_match(path))
        .cloned()
        .collect())
}

#[doc(hidden)]
pub struct RulePathFilter(kernel::RulePathFilter);

enum FilterMode {
    Files,
    Directories,
    Coverage,
}

impl RulePathFilter {
    #[doc(hidden)]
    pub fn new(root: &Path, config: &NoMistakesConfig, rule: &RuleDef) -> Result<Self> {
        let mut inferred_roots = crate::codebase::config::InferredRoots::default();
        Self::new_with_inferred(root, config, rule, &mut inferred_roots)
    }

    #[doc(hidden)]
    pub fn with_directory_scope(
        root: &Path,
        config: &NoMistakesConfig,
        rule: &RuleDef,
    ) -> Result<Self> {
        let mut inferred_roots = crate::codebase::config::InferredRoots::default();
        Self::build(
            root,
            config,
            rule,
            &mut inferred_roots,
            false,
            FilterMode::Directories,
        )
    }

    #[doc(hidden)]
    pub fn may_match_below(&self, directory: &Path) -> bool {
        self.0.may_match_below(directory)
    }

    #[doc(hidden)]
    pub fn matches_path(
        root: &Path,
        config: &NoMistakesConfig,
        rule: &RuleDef,
        path: &str,
    ) -> Result<bool> {
        Ok(Self::new(root, config, rule)?.is_match(Path::new(path)))
    }

    fn new_with_external_projects(
        root: &Path,
        config: &NoMistakesConfig,
        rule: &RuleDef,
    ) -> Result<Self> {
        let mut inferred_roots = crate::codebase::config::InferredRoots::default();
        Self::build(
            root,
            config,
            rule,
            &mut inferred_roots,
            true,
            FilterMode::Files,
        )
    }

    pub fn new_with_inferred(
        root: &Path,
        config: &NoMistakesConfig,
        rule: &RuleDef,
        inferred_roots: &mut crate::codebase::config::InferredRoots,
    ) -> Result<Self> {
        let allow_external_projects = rule.rule == super::test_no_duplicate_bodies::RULE_ID;
        Self::build(
            root,
            config,
            rule,
            inferred_roots,
            allow_external_projects,
            FilterMode::Files,
        )
    }

    /// Includes select work for this run. Only exclusions narrow the audit universe.
    pub(crate) fn for_coverage(
        root: &Path,
        config: &NoMistakesConfig,
        rule: &RuleDef,
        inferred: &mut crate::codebase::config::InferredRoots,
    ) -> Result<Self> {
        Self::build(root, config, rule, inferred, false, FilterMode::Coverage)
    }

    fn build(
        root: &Path,
        config: &NoMistakesConfig,
        rule: &RuleDef,
        inferred_roots: &mut crate::codebase::config::InferredRoots,
        allow_external_projects: bool,
        mode: FilterMode,
    ) -> Result<Self> {
        let root = normalize_path(root);
        let coverage = matches!(mode, FilterMode::Coverage);
        let projects = rule.projects.iter().filter_map(|name| {
            let project = config.projects.get(name)?;
            let project_root = super::target_project_root(&root, project, inferred_roots)?;
            let project_root = if rule.rule == super::test_no_duplicate_bodies::RULE_ID {
                normalize_path(&project_root)
            } else {
                project_root
            };
            Some(ProjectScope {
                name,
                root: project_root,
                include: if coverage { &[] } else { &project.include },
                exclude: &project.exclude,
            })
        });
        let scope = RuleScope {
            id: &rule.rule,
            include: if coverage { &[] } else { &rule.include },
            exclude: &rule.exclude,
            // Test targets without project selectors use the configured default target.
            // With explicit projects, the repository match would bypass their filters.
            repository: rule.applies_to_repository()
                || (has_test_target(rule) && rule.projects.is_empty()),
            allow_external_projects,
        };
        if matches!(mode, FilterMode::Directories) {
            kernel::RulePathFilter::with_directory_scope(&root, scope, projects).map(Self)
        } else {
            kernel::RulePathFilter::new(&root, scope, projects).map(Self)
        }
    }

    #[doc(hidden)]
    pub fn is_match(&self, path: &Path) -> bool {
        self.0.is_match(path)
    }

    pub(crate) fn into_kernel(self) -> kernel::RulePathFilter {
        self.0
    }
}

fn has_test_target(rule: &RuleDef) -> bool {
    !rule.tests.bun.is_empty() || !rule.tests.vitest.is_empty() || !rule.tests.playwright.is_empty()
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;

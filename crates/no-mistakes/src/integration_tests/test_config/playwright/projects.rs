use super::patterns::{materialize_patterns, DEFAULT_TEST_MATCH};
use super::{ParsedPlaywrightConfig, Patterns};
use crate::codebase::playwright_facts::test_patterns::PatternOptions;
use crate::codebase::testing_analysis::integration::DirectoryFallback;
use crate::integration_tests::project_config::DirectoryPolicy;
use crate::integration_tests::types::ConfigProject;
use std::path::{Path, PathBuf};

impl ParsedPlaywrightConfig {
    pub(in crate::integration_tests) fn into_projects_from_visible(
        self,
        root: &Path,
        config: &str,
        visible: Option<&crate::fx::PathSet>,
    ) -> anyhow::Result<Vec<ConfigProject>> {
        anyhow::ensure!(
            visible.is_some()
                || self.projects.iter().all(|project| {
                    project.directory_unknown
                        || (project.test_match.regexes.is_empty()
                            && project.test_ignore.regexes.is_empty())
                }),
            "{config}: Playwright RegExp matchers require the caller-owned visible file inventory; pass the prepared inventory to project projection"
        );
        let empty = crate::fx::PathSet::default();
        let visible = visible.unwrap_or(&empty);
        Ok(self
            .projects
            .into_iter()
            .map(|project| {
                let retain = !project.test_match.regexes.is_empty()
                    || !project.test_ignore.regexes.is_empty();
                let (scope, include, exclude, matcher_warnings) = if project.directory_unknown {
                    (None, Vec::new(), Vec::new(), Vec::new())
                } else {
                    let test_dir = project.test_dir(root);
                    let linked = crate::integration_tests::runner_config::linked_visible_files(
                        "playwright",
                        config,
                        project.runner_project_arg.as_deref(),
                        std::slice::from_ref(&test_dir),
                        retain.then_some(visible),
                    );
                    let visible = linked.as_ref().unwrap_or(visible);
                    let matcher_warnings = project
                        .test_match
                        .warnings
                        .iter()
                        .chain(project.test_ignore.warnings.iter())
                        .cloned()
                        .collect();
                    let scope = crate::codebase::ts_source::relative_slash_path(root, &test_dir);
                    (
                        Some(scope),
                        materialize_patterns(root, &test_dir, &project.test_match, visible, true),
                        materialize_patterns(root, &test_dir, &project.test_ignore, visible, false),
                        matcher_warnings,
                    )
                };
                let matcher = (project.directory_unknown || retain).then(|| {
                    Box::new(DirectoryFallback {
                        names_complete: self.names_complete,
                        patterns: PatternOptions {
                            test_match: project.test_match,
                            test_ignore: project.test_ignore,
                        },
                    })
                });
                let (directory_fallback, playwright_patterns) = if project.directory_unknown {
                    (matcher, None)
                } else {
                    (None, matcher)
                };
                ConfigProject {
                    config: Some(config.to_string()),
                    vitest_setup: self.setups.clone(),
                    policy_name: project.policy_name,
                    runner_project_arg: project.runner_project_arg,
                    playwright_storage_state: project.storage_state,
                    playwright_dependencies: project.dependencies,
                    playwright_name_unresolved: project.name_unresolved,
                    scope,
                    include,
                    exclude,
                    jest: None,
                    directory_fallback,
                    playwright_patterns,
                    declared_deadlines: project.deadlines,
                    matcher_warnings,
                    ..Default::default()
                }
            })
            .collect())
    }
}

pub(in super::super) fn default_test_match() -> Patterns {
    Patterns {
        globs: DEFAULT_TEST_MATCH
            .iter()
            .map(|glob| glob.to_string())
            .collect(),
        ..Default::default()
    }
}

pub(super) fn project_line(root_object: &oxc_ast::ast::ObjectExpression<'_>, source: &str) -> u32 {
    use oxc_span::GetSpan;
    // Locating the diagnostic must not follow a cyclic or opaque spread again.
    let start = root_object
        .properties
        .iter()
        .rev()
        .find_map(|property| match property {
            oxc_ast::ast::ObjectPropertyKind::ObjectProperty(p)
                if super::shared::property_key_name(&p.key).as_deref() == Some("projects") =>
            {
                Some(p.value.span().start)
            }
            _ => None,
        })
        .unwrap_or(root_object.span().start);
    source_line(source, start)
}

pub(super) fn source_line(source: &str, start: u32) -> u32 {
    source[..start as usize]
        .bytes()
        .filter(|b| *b == b'\n')
        .count() as u32
        + 1
}

impl super::Options {
    pub(super) fn directory_known(&self, policy: DirectoryPolicy<'_>) -> anyhow::Result<bool> {
        match (self.validate_directory(), policy) {
            (Ok(()), _) => Ok(true),
            (Err(error), DirectoryPolicy::Strict) => Err(error),
            (Err(_), DirectoryPolicy::Ownership(_)) => Ok(false),
            (Err(error), DirectoryPolicy::KnownOnly(first)) => {
                first.get_or_init(|| error.to_string());
                Ok(false)
            }
        }
    }

    // Validate after applying spreads: a later data property can replace a getter.
    pub(super) fn validate_directory(&self) -> anyhow::Result<()> {
        if let Some(error) = &self.directory_error {
            anyhow::bail!("{error}");
        }
        crate::playwright::playwright_config::validate_directory_accessor(
            self.directory_accessor.as_deref(),
            self.name.as_deref(),
        )
    }
}

impl super::PlaywrightProject {
    pub(super) fn test_dir(&self, root: &Path) -> PathBuf {
        // Scope and matcher strings must use the same spelling as the inventory.
        let dir = crate::config::resolve(root, &self.config_dir);
        crate::codebase::ts_resolver::normalize_path(&dir.join(Path::new(&self.test_dir)))
    }
}

pub(super) fn effective_directory_known(
    project: &super::Options,
    root: &super::Options,
    policy: DirectoryPolicy<'_>,
    any_unknown: &mut bool,
) -> anyhow::Result<bool> {
    let known_only = !matches!(policy, DirectoryPolicy::Strict);
    let mut is_unknown = |flag| {
        *any_unknown |= flag;
        flag && known_only
    };
    if is_unknown(project.directory_unknown) || !project.directory_known(policy)? {
        return Ok(false);
    }
    if project.test_dir.is_none()
        && (is_unknown(root.directory_unknown) || !root.directory_known(policy)?)
    {
        return Ok(false);
    }
    Ok(true)
}

pub(super) fn record_unknown_directory(
    path: &Path,
    root_object: &oxc_ast::ast::ObjectExpression<'_>,
    source: &str,
) {
    crate::integration_tests::runner_config::record_unresolved_projects(
        path,
        project_line(root_object, source),
        crate::codebase::playwright_hooks::UnresolvedPlaywrightCause::Directory,
    );
}

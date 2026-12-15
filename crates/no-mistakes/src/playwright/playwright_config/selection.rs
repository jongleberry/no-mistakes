mod visible;
use super::load::{resolved_config_path, select_loaded};
use super::{parse, PlaywrightConfig, UnresolvedProjects};
use crate::codebase::ts_source::SourceStore;
use anyhow::Result;
use rayon::prelude::*;
use std::path::{Path, PathBuf};

pub(crate) fn load(
    root: &Path,
    paths: &[PathBuf],
    selected: Option<&str>,
    sources: Option<&SourceStore>,
    graph: Option<&GraphProjects<'_>>,
) -> Result<PlaywrightConfig> {
    let read = |path: &PathBuf| -> Result<_> {
        let path = resolved_config_path(root, path);
        let source = SourceStore::read_prepared_or_open(sources, &path).map_err(|error| {
            anyhow::anyhow!("Cannot read Playwright config {}: {error}", path.display())
        })?;
        let (config, failures) = parse::parse_selection(
            &source,
            &path,
            path.parent().unwrap_or(root),
            sources,
            graph.map(|g| (g, selected)),
            selected.is_none() && paths.len() == 1,
        )?;
        Ok(((path, config), failures))
    };
    let parsed: Vec<_> = if crate::ast::request_parse_cache_active() {
        paths.iter().map(read).collect::<Result<_>>()?
    } else {
        paths.par_iter().map(read).collect::<Result<_>>()?
    };
    let mut loaded = Vec::with_capacity(parsed.len());
    for (entry, failures) in parsed {
        for (_, error) in failures {
            let Some(unresolved) = error.downcast_ref::<UnresolvedProjects>() else {
                return Err(error);
            };
            if selected
                .zip(entry.1.name.as_deref())
                .is_some_and(|(want, name)| want != name)
            {
                continue;
            }
            if let Some(issues) = graph.and_then(|graph| graph.unresolved) {
                issues.lock().unwrap().insert(
                    crate::codebase::playwright_hooks::UnresolvedPlaywrightProject {
                        path: entry.0.clone(),
                        line: unresolved.1,
                        cause: unresolved.2,
                    },
                );
                continue;
            }
            return Err(error);
        }
        loaded.push(entry);
    }
    select_loaded(root, paths, selected, &loaded)
}

use crate::codebase::ts_resolver::{ImportResolver, TsConfig};
use std::sync::Arc;

pub(crate) struct GraphProjects<'a> {
    pub(crate) catalog: Option<&'a crate::codebase::ts_resolver::TsConfigCatalog>,
    pub(crate) unresolved: Option<&'a crate::codebase::playwright_hooks::UnresolvedProjects>,
    tsconfig: &'a TsConfig,
    pub(crate) sources: Arc<SourceStore>,
}

pub(super) struct RecoveredProjects {
    pub(super) projects: Vec<super::types::TestProject>,
    pub(super) unresolved: Option<(
        u32,
        crate::codebase::playwright_hooks::UnresolvedPlaywrightCause,
    )>,
}

impl<'a> GraphProjects<'a> {
    pub(crate) fn new(tsconfig: &'a TsConfig, sources: Arc<SourceStore>) -> Self {
        Self {
            tsconfig,
            sources,
            catalog: None,
            unresolved: None,
        }
    }

    pub(super) fn resolve(
        &self,
        program: &oxc_ast::ast::Program<'_>,
        object: &oxc_ast::ast::ObjectExpression<'_>,
        source: &str,
        path: &Path,
        config_dir: &Path,
        root: &mut super::types::ParsedOptions,
    ) -> Result<RecoveredProjects> {
        let scoped;
        let legacy;
        let resolver: &dyn crate::codebase::ts_resolver::ImportResolution =
            if let Some(catalog) = self.catalog {
                scoped =
                    crate::codebase::ts_resolver::ScopedImportResolver::from_visible(catalog, self);
                &scoped
            } else {
                legacy = ImportResolver::new(self.tsconfig).with_visible_lookup(self);
                &legacy
            };
        let uncertain = |patterns: &Option<crate::playwright::test_patterns::Patterns>| {
            patterns
                .as_ref()
                .is_some_and(|patterns| !patterns.warnings.is_empty())
        };
        let recover_root = root.directory_unknown
            || uncertain(&root.test_match)
            || uncertain(&root.test_ignore)
            || root.base_url.is_unknown()
            || root.test_id_attribute.is_unknown();
        let resolved_graph = crate::integration_tests::runner_config::with_request_sources(
            Arc::clone(&self.sources),
            || {
                crate::integration_tests::graph_project_options(
                    program,
                    object,
                    source,
                    path,
                    resolver,
                    recover_root,
                )
            },
        )?;
        let (projects, mut unresolved, recovered_root) = (
            resolved_graph.projects,
            resolved_graph.unresolved,
            resolved_graph.root,
        );
        if let Some(resolved) = recovered_root {
            if root.directory_unknown {
                root.directory_unknown = resolved.directory_unknown;
                root.test_dir = resolved.test_dir;
                root.directory_accessor = resolved.directory_accessor;
            }
            if uncertain(&root.test_match) {
                root.test_match = resolved.test_match;
            }
            if uncertain(&root.test_ignore) {
                root.test_ignore = resolved.test_ignore;
            }
            let (use_base, use_id) = resolved.browser_use.unwrap_or_default();
            if root.base_url.is_unknown() {
                root.base_url = use_base.combine(resolved.base_url);
            }
            if root.test_id_attribute.is_unknown() {
                root.test_id_attribute = use_id.combine(resolved.test_id_attribute);
            }
        }
        let mut any_unknown_dir = false;
        let projects = projects
            .into_iter()
            .filter(|project| {
                let known = !project.directory_unknown
                    && (!root.directory_unknown || project.test_dir.is_some());
                any_unknown_dir |= !known;
                known
            })
            .map(|project| {
                let (base_url, test_id_attribute) = project.browser_use.unwrap_or_default();
                let options = super::types::ParsedOptions {
                    name: project.name,
                    test_dir: project.test_dir,
                    test_match: project.test_match,
                    test_ignore: project.test_ignore,
                    ..Default::default()
                };
                let mut merged = super::merge::merge_project(config_dir, root, Some(options))?;
                merged.base_url = base_url.resolve(project.base_url, merged.base_url);
                merged.test_id_attribute =
                    test_id_attribute.resolve(project.test_id_attribute, merged.test_id_attribute);
                Ok(merged)
            })
            .collect::<Result<Vec<_>>>()?;
        if unresolved.is_none() && any_unknown_dir {
            unresolved = Some((
                super::ast_nav::projects_line(object, source),
                crate::codebase::playwright_hooks::UnresolvedPlaywrightCause::Directory,
            ));
        }
        Ok(RecoveredProjects {
            projects,
            unresolved,
        })
    }
}

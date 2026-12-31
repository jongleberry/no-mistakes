use super::{GraphProjectResolver, ParsedOptions, PlaywrightConfig, RecoveredProjects};
use crate::codebase::ts_resolver::{
    ImportResolution, ImportResolver, ScopedImportResolver, TsConfig, TsConfigCatalog,
    VisiblePathLookup,
};
use crate::codebase::ts_source::SourceStore;
use anyhow::Result;
use no_mistakes_ts_analysis::source_access::SourceAccess;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(crate) fn load(
    root: &Path,
    paths: &[PathBuf],
    selected: Option<&str>,
    sources: Option<&SourceStore>,
    graph: Option<&GraphProjects<'_>>,
) -> Result<PlaywrightConfig> {
    let source_access = sources.map(|s| s as &dyn SourceAccess);
    let resolver = graph.map(|g| g as &dyn GraphProjectResolver);
    let unresolved = graph.and_then(|g| g.unresolved);
    super::load_with_resolver(root, paths, selected, source_access, resolver, unresolved)
}
pub(crate) struct GraphProjects<'a> {
    // Request diagnostics can still use the config's test scope when its
    // project list is unresolved. Never use this scope as a resolved origin.
    pub(crate) request_scopes:
        Option<std::sync::Mutex<std::collections::BTreeMap<PathBuf, super::TestProject>>>,
    pub(crate) catalog: Option<&'a TsConfigCatalog>,
    pub(crate) unresolved: Option<&'a crate::codebase::playwright_hooks::UnresolvedProjects>,
    tsconfig: &'a TsConfig,
    pub(crate) sources: Arc<SourceStore>,
}

impl<'a> GraphProjects<'a> {
    pub(crate) fn new(tsconfig: &'a TsConfig, sources: Arc<SourceStore>) -> Self {
        Self {
            tsconfig,
            sources,
            request_scopes: None,
            catalog: None,
            unresolved: None,
        }
    }
}

impl GraphProjectResolver for GraphProjects<'_> {
    fn resolve_projects(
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
        let resolver: &dyn ImportResolution = if let Some(catalog) = self.catalog {
            scoped = ScopedImportResolver::from_visible(catalog, self);
            &scoped
        } else {
            legacy = ImportResolver::new(self.tsconfig).with_visible_lookup(self);
            &legacy
        };
        let uncertain =
            |patterns: &Option<no_mistakes_playwright::facts::test_patterns::Patterns>| {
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
                let direct_base = project.base_url.clone();
                let direct_id = project.test_id_attribute.clone();
                let options = ParsedOptions {
                    name: project.name,
                    test_dir: project.test_dir,
                    test_match: project.test_match,
                    test_ignore: project.test_ignore,
                    ..Default::default()
                };
                let mut merged = super::merge::merge_project(config_dir, root, Some(options))?;
                let combined_base = base_url.combine(direct_base);
                let combined_id = test_id_attribute.combine(direct_id);
                merged.unreadable_browser_settings =
                    no_mistakes_playwright::playwright_config::collect_unreadable([
                        (&combined_base, &root.base_url),
                        (&combined_id, &root.test_id_attribute),
                    ]);
                merged.base_url = combined_base.resolve(None, merged.base_url);
                merged.test_id_attribute = combined_id.resolve(None, merged.test_id_attribute);
                Ok(merged)
            })
            .collect::<Result<Vec<_>>>()?;
        if unresolved.is_none() && any_unknown_dir {
            unresolved = Some((
                super::ast_nav::projects_line(object, source),
                crate::codebase::playwright_hooks::UnresolvedPlaywrightCause::Directory,
            ));
        }
        if let Some(scopes) = &self.request_scopes {
            if unresolved.is_some() && !root.directory_unknown {
                if let Ok(scope) = super::merge::merge_project(config_dir, root, None) {
                    scopes.lock().unwrap().insert(path.to_owned(), scope);
                }
            }
        }
        Ok(RecoveredProjects {
            projects,
            unresolved,
        })
    }
}

impl VisiblePathLookup for GraphProjects<'_> {
    fn contains_visible(&self, path: &Path) -> bool {
        self.sources.inventory().id_for_path(path).is_some()
    }

    fn visible_len(&self) -> usize {
        self.sources.inventory().len()
    }

    fn visible_cache_key(&self) -> Vec<PathBuf> {
        self.sources.inventory().paths().as_ref().clone()
    }

    fn visit_visible(&self, visit: &mut dyn FnMut(&Path)) {
        for path in self.sources.inventory().paths().iter() {
            visit(path);
        }
    }
}

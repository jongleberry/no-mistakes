use super::{urls, GraphEdgeBuildInputs, SourceStore, TestProjectDiscovery};
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Default)]
pub(crate) struct RequestProjects {
    projects: Vec<TestProjectDiscovery>,
    pub(crate) failure: Option<Arc<str>>,
}

impl RequestProjects {
    pub(super) fn base_urls(&self, root: &Path, path: &Path) -> urls::BaseUrlInfo<'_> {
        let applicable = urls::applicable_projects(root, path, &self.projects);
        let mut base = urls::base_urls_for(&applicable);
        base.any_unreadable |= self.failure.is_some();
        base
    }
}

pub(super) fn load_playwright_projects(
    edge_inputs: &GraphEdgeBuildInputs<'_>,
    sources: &Arc<SourceStore>,
) -> RequestProjects {
    let mut specs: Vec<(&[PathBuf], Option<&str>)> = edge_inputs
        .playwright_settings
        .settings
        .iter()
        .filter(|s| !s.playwright_configs.is_empty())
        .map(|s| (s.playwright_configs.as_slice(), s.project.as_deref()))
        .collect();
    if specs.is_empty() {
        if let Some(options) = edge_inputs.config_options {
            if !options.playwright_configs.is_empty() {
                specs.push((options.playwright_configs.as_slice(), None));
            }
        }
    }
    load_playwright_projects_from_specs(
        edge_inputs.root,
        &specs,
        edge_inputs.tsconfig,
        edge_inputs.tsconfig_catalog,
        sources,
    )
}

pub(super) fn load_playwright_projects_from_specs(
    root: &Path,
    specs: &[(&[PathBuf], Option<&str>)],
    tsconfig: &crate::codebase::ts_resolver::TsConfig,
    catalog: Option<&crate::codebase::ts_resolver::TsConfigCatalog>,
    sources: &Arc<SourceStore>,
) -> RequestProjects {
    let mut graph_projects =
        crate::playwright::playwright_config::GraphProjects::new(tsconfig, Arc::clone(sources));
    graph_projects.catalog = catalog;
    let stub = crate::playwright::config::Settings::default();
    let mut out = RequestProjects::default();
    let mut failed = std::collections::BTreeSet::new();
    for &(configs, project) in specs {
        // A named selection needs the whole group to resolve its name.
        // Otherwise a broken sibling must not discard known origins.
        let groups = if project.is_some() { configs.len() } else { 1 };
        for paths in configs.chunks(groups.max(1)) {
            let discovery = crate::playwright::playwright_config::load_selected(
                root,
                paths,
                project,
                Some(sources.as_ref()),
                Some(&graph_projects),
            )
            .and_then(|loaded| {
                crate::playwright::analysis::discover::build_project_discovery(root, &stub, &loaded)
            });
            match discovery {
                Ok(built) => out.projects.extend(built),
                Err(_) => failed.extend(
                    paths
                        .iter()
                        .map(|path| crate::playwright::fsutil::relative_string(root, path)),
                ),
            }
        }
    }
    if !failed.is_empty() {
        let names = failed.into_iter().collect::<Vec<_>>().join(", ");
        out.failure = Some(
            format!(
                "Cannot read Playwright baseURL from {names}. Check the config and its projects."
            )
            .into(),
        );
    }
    out
}

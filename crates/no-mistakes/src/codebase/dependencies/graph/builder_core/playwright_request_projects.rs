use super::{urls, GraphEdgeBuildInputs, SourceStore, TestProjectDiscovery};
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Default)]
pub(crate) struct RequestProjects {
    projects: Vec<TestProjectDiscovery>,
    failed: std::collections::BTreeMap<String, Vec<TestProjectDiscovery>>,
}

impl RequestProjects {
    pub(super) fn base_urls(&self, root: &Path, path: &Path) -> urls::BaseUrlInfo<'_> {
        let readable = urls::applicable_projects(root, path, &self.projects);
        if self.failed.is_empty() {
            return urls::base_urls_for(&readable);
        }
        let owns = |project: &TestProjectDiscovery| {
            use crate::playwright::fsutil::{relative_string, slash_path};
            path.starts_with(&project.test_dir)
                && project
                    .selected(
                        &relative_string(root, path),
                        &relative_string(&project.test_dir, path),
                        &slash_path(path),
                    )
                    .is_some()
        };
        let known = readable.iter().any(|p| owns(p));
        let mut uncertain = false;
        let mut matched = false;
        let names: Vec<_> = self
            .failed
            .iter()
            .filter_map(|(name, scopes)| {
                let hit = scopes.iter().any(&owns);
                matched |= hit;
                uncertain |= scopes.is_empty();
                (hit || scopes.is_empty()).then_some(name.as_str())
            })
            .collect();
        // A readable project's fallback for shared helpers must not supply
        // an origin for a spec matched only by a failed config.
        let mut base = urls::base_urls_for(if matched && !known { &[] } else { &readable });
        if !names.is_empty() {
            base.any_unreadable = true;
            let configs = names.join(", ");
            base.failure = Some(if known || uncertain || names.len() > 1 {
                format!("Cannot resolve Playwright request. Check the static path and which project owns this file. The baseURL may be unreadable in {configs}.")
            } else {
                format!("Cannot read Playwright baseURL from {configs}. Check the config and its projects.")
            }.into());
        }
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

    for &(configs, project) in specs {
        // A named selection needs the whole group to resolve its name.
        // Otherwise a broken sibling must not discard known origins.
        let groups = if project.is_some() { configs.len() } else { 1 };
        for paths in configs.chunks(groups.max(1)) {
            graph_projects.request_scopes = Some(Default::default());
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
                Err(_) => {
                    let mut scopes = graph_projects
                        .request_scopes
                        .take()
                        .unwrap()
                        .into_inner()
                        .unwrap();
                    for path in paths {
                        let name = crate::playwright::fsutil::relative_string(root, path);
                        let resolved =
                            crate::playwright::playwright_config::resolved_config_path(root, path);
                        let scope = scopes.remove(&resolved).and_then(|project| {
                            let config = crate::playwright::playwright_config::PlaywrightConfig {
                                name: None,
                                projects: vec![project],
                            };
                            crate::playwright::analysis::discover::build_project_discovery(
                                root, &stub, &config,
                            )
                            .ok()
                        });
                        out.failed.insert(name, scope.unwrap_or_default());
                    }
                }
            }
        }
    }
    out
}

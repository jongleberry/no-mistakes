use super::super::shared::Target;
use super::next;
use crate::codebase::config::VITE_CONFIG_NAMES;
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_symbols::Export;
use crate::config::v2::schema::{NoMistakesConfig, ProjectType};
use crate::integration_tests::project_config::{resolve_config_path, vitest_root_config};
use crate::integration_tests::runner_config::{
    prepare_vitest_configs_with_catalog, RunnerConfigSpec,
};
use crate::integration_tests::types::Framework;
use std::path::Path;
use std::sync::Arc;

pub(super) fn contract(
    target: &Target,
    export: &Export,
    config: &NoMistakesConfig,
    vitest_active: bool,
) -> Option<&'static str> {
    if !next::is_default_value(export) {
        return None;
    }
    if vitest_active {
        return Some("vitest-config");
    }
    vite_config(target, config).then_some("vite-config")
}

/// Whether the configured Vitest selection consumes this config file, either
/// directly or as a static project config another selected config names.
pub(super) fn vitest_config(
    target: &Target,
    config: &NoMistakesConfig,
    tsconfig_catalog: &Arc<crate::codebase::ts_resolver::TsConfigCatalog>,
) -> bool {
    let vitest = &config.tests.vitest;
    if vitest.configs.is_none() && vitest.projects.is_empty() {
        return false;
    }
    let visible = target.visible_paths.paths_for(&target.root);
    let mut prepared = prepare_vitest_configs_with_catalog(
        &target.root,
        config,
        visible.as_ref().as_slice(),
        Arc::clone(tsconfig_catalog),
        Arc::clone(&target.sources),
    );
    prepared
        .specs
        .retain(|spec| spec.framework == Framework::Vitest);
    // Discovery lists candidates in runner order. Explicit configs can select several.
    if vitest.configs.is_none() {
        prepared.specs.truncate(1);
        if let Some(raw) = vitest_root_config(&target.root, target.visible_files()) {
            let path = resolve_config_path(&target.root, &raw);
            if path == target.abs_file {
                return true;
            }
            // A workspace owns project discovery even when a root config supplies options.
            if prepared.specs.is_empty() {
                prepared.specs.push(RunnerConfigSpec {
                    framework: Framework::Vitest,
                    raw,
                    path,
                });
            }
        }
    }
    if prepared
        .specs
        .iter()
        .any(|spec| spec.path == target.abs_file)
    {
        return true;
    }
    if prepared.specs.is_empty() {
        return false;
    }
    let projects = prepared
        .parse_all()
        .and_then(|parsed| parsed.projects_for(&prepared, Framework::Vitest));
    projects.is_ok_and(|projects| {
        projects.iter().any(|project| {
            project
                .additional_config()
                .is_some_and(|path| resolve_config_path(&target.root, path) == target.abs_file)
        })
    })
}

fn vite_config(target: &Target, config: &NoMistakesConfig) -> bool {
    if !target
        .abs_file
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| VITE_CONFIG_NAMES.contains(&name))
    {
        return false;
    }
    let Some(parent) = target.abs_file.parent() else {
        return false;
    };
    let parent = normalize_path(parent);
    // Vite loads the first existing default config in its search order.
    if VITE_CONFIG_NAMES
        .iter()
        .map(|name| parent.join(name))
        .find(|path| target.visible_files().contains(path))
        .as_ref()
        != Some(&target.abs_file)
    {
        return false;
    }
    let inferred = target
        .sources
        .inferred_roots_for_projects(&target.root, config.projects.values());
    config
        .projects
        .values()
        .filter(|project| project.type_.as_ref() == Some(&ProjectType::Vitejs))
        .any(|project| {
            project_root(&target.root, project.root.as_deref(), &inferred)
                .is_some_and(|root| root == parent)
        })
}

fn project_root(
    root: &Path,
    configured: Option<&str>,
    inferred: &crate::codebase::config::InferredRoots,
) -> Option<std::path::PathBuf> {
    configured
        .map(|path| normalize_path(&crate::config::resolve(root, Path::new(path))))
        .or_else(|| inferred.vitejs.as_ref().and_then(|root| root.clone()))
}

use super::super::super::shared::Target;
use crate::config::v2::schema::NoMistakesConfig;
use crate::integration_tests::project_config::{resolve_config_path, vitest_root_config};
use crate::integration_tests::runner_config::{
    prepare_vitest_configs_with_catalog, PreparedIntegrationRunnerConfigs, RunnerConfigSpec,
};
use crate::integration_tests::types::Framework;
use std::path::Path;
use std::sync::Arc;

pub(super) fn prepare(
    target: &Target,
    config: &NoMistakesConfig,
    tsconfig_catalog: &Arc<crate::codebase::ts_resolver::TsConfigCatalog>,
) -> (PreparedIntegrationRunnerConfigs, bool) {
    let vitest = &config.tests.vitest;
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
                return (prepared, true);
            }
            if prepared.specs.is_empty() {
                prepared.specs.push(RunnerConfigSpec {
                    framework: Framework::Vitest,
                    raw,
                    path,
                });
            }
        }
    }
    let selected = prepared
        .specs
        .iter()
        .any(|spec| spec.path == target.abs_file);
    (prepared, selected)
}

// Vitest's resolveTestProjectConfigs applies CONFIG_REGEXP to both explicit
// files and glob matches. Directory discovery uses a narrower extension list.
pub(super) fn project_config_name(path: &Path) -> bool {
    static NAME: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"^vite(?:st)?(?:\.[a-zA-Z0-9_-]+)?\.config\.").unwrap()
    });
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| NAME.is_match(name))
}

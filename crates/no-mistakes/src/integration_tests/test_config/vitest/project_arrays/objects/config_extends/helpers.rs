use super::{Options, Path};

pub(super) fn normalize_inherited_root(inherited: &mut Options, path: &Path) {
    let Some(root) = inherited.root.as_deref() else {
        return;
    };
    if !root.is_absolute() {
        inherited.root = Some(crate::codebase::ts_resolver::normalize_path(
            &path.parent().unwrap_or(Path::new(".")).join(root),
        ));
    }
}

pub(super) fn append_setup_dependency(
    options: &mut Options,
    dependency: super::VitestSetupDependency,
) {
    let mut setups = vec![dependency];
    setups.extend(options.setup_files.take().unwrap_or_default());
    options.setup_files = Some(setups);
}

pub(super) fn merge_inherited_plugins(options: &mut Options, inherited: &mut Options) {
    // Vite joins the base's plugins with the project's own, so the base's
    // Storybook plugin still runs unless the project lists one itself.
    options.plugins_declared |= inherited.plugins_declared;
    options.unread_storybook = options
        .unread_storybook
        .take()
        .or(inherited.unread_storybook.take());
    options.storybook = options.storybook.take().or(inherited.storybook.take());
    options.workers_pool = options.workers_pool.or(inherited.workers_pool);
    options.workers_pool_inputs =
        crate::integration_tests::test_config::vitest::project_arrays::WorkersPoolInputs::merge_over(
            inherited.workers_pool_inputs.take(),
            options.workers_pool_inputs.take(),
        );
    options.workers_plugin_inputs =
        crate::integration_tests::test_config::vitest::project_arrays::WorkersPluginInputs::combine(
            inherited.workers_plugin_inputs.take(),
            options.workers_plugin_inputs.take(),
        );
}

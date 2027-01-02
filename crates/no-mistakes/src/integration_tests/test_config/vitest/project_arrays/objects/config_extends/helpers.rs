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
    options.plugins_declared |= inherited.plugins_declared;
    options.unread_storybook = options
        .unread_storybook
        .take()
        .or(inherited.unread_storybook.take());
    options.storybook = crate::integration_tests::test_config::vitest::storybook::join(
        inherited.storybook.take(),
        options.storybook.take(),
    );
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

pub(super) fn merge_inherited_aliases(options: &mut Options, inherited: &mut Options) {
    use crate::integration_tests::test_config::vitest::options::combined_vitest_aliases;
    options.test_aliases = combined_vitest_aliases(
        std::mem::take(&mut options.test_aliases),
        std::mem::take(&mut inherited.test_aliases),
    );
    options.aliases = combined_vitest_aliases(
        std::mem::take(&mut options.aliases),
        std::mem::take(&mut inherited.aliases),
    );
    options.alias_site = options.alias_site.take().or(inherited.alias_site.take());
    options.test_alias_site = options
        .test_alias_site
        .take()
        .or(inherited.test_alias_site.take());
}

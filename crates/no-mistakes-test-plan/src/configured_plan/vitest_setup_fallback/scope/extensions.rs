use super::{ConfigProject, Path, VitestSetupDependency};
use no_mistakes_core::integration_tests::types::VitestSetupField;
use no_mistakes_core::tests::TestFramework;

pub fn candidate(
    framework: TestFramework,
    project: &ConfigProject,
    setup: &VitestSetupDependency,
    scope: &Path,
    changed: &Path,
) -> bool {
    if changed.starts_with(scope) {
        // In scope, Vitest loaders can also load assets such as stylesheets.
        return framework != TestFramework::Jest || is_module(project, changed);
    }

    // A computed setup can escape the config directory. Inside a shared
    // config tree, keep expression dependencies scoped to their project
    // and traced helpers. An unread list write has no expression to trace.
    framework == TestFramework::Vitest
        && setup.conservative_specifiers.is_empty()
        && matches!(
            setup.field,
            VitestSetupField::SetupFiles | VitestSetupField::GlobalSetup
        )
        && (setup.dynamic_expression.is_none()
            || !setup
                .declaration_path
                .parent()
                .is_some_and(|dir| changed.starts_with(dir)))
        && no_mistakes_core::codebase::ts_source::is_oxc_runtime_source_path(changed)
}

pub use no_mistakes_core::tests::plan_config::is_jest_module as is_module;

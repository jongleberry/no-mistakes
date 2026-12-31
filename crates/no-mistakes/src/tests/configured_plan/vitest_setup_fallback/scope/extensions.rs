use super::{ConfigProject, Path, VitestSetupDependency};
use crate::integration_tests::types::VitestSetupField;
use crate::tests::TestFramework;
use no_mistakes_testing_engine::vitest_project_merge::ModuleExtensions;

pub(super) fn candidate(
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
        && oxc_span::SourceType::from_path(changed)
            .is_ok_and(|source| !source.is_typescript_definition())
}

pub(in crate::tests) fn is_module(project: &ConfigProject, changed: &Path) -> bool {
    let extensions = project.jest.as_ref().map(|jest| &jest.module_extensions);
    matches!(extensions, Some(ModuleExtensions::Unknown))
        || oxc_span::SourceType::from_path(changed).is_ok()
        || changed.extension().and_then(|ext| ext.to_str()).is_some_and(|ext| {
            matches!(ext, "json" | "node")
                || matches!(extensions, Some(ModuleExtensions::Known(list)) if list.iter().any(|candidate| candidate == ext))
        })
}

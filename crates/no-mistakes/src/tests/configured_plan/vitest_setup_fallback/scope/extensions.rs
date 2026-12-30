use super::{ConfigProject, Path};

use crate::tests::TestFramework;

pub(super) fn candidate(
    framework: TestFramework,
    project: &ConfigProject,
    setup: &super::VitestSetupDependency,
    changed: &Path,
) -> bool {
    // Synthetic callback dependencies cover possible module additions. Explicit
    // triggers and dynamic expressions keep their own broader input scope.
    if framework != TestFramework::Jest
        && (framework != TestFramework::Vitest || setup.dynamic_expression.is_some())
    {
        return true;
    }
    is_module(project, changed)
}

pub(in crate::tests::configured_plan) fn is_module(
    project: &ConfigProject,
    changed: &Path,
) -> bool {
    oxc_span::SourceType::from_path(changed).is_ok()
        || changed
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| {
                matches!(ext, "json" | "node")
                    || project.jest.as_ref().is_some_and(|jest| {
                        jest.module_extensions
                            .iter()
                            .any(|candidate| candidate == ext)
                    })
            })
}

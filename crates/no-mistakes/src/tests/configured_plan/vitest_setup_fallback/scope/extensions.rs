use super::{ConfigProject, Path};
use crate::tests::TestFramework;
use no_mistakes_testing_engine::vitest_project_merge::ModuleExtensions;

pub(super) fn candidate(framework: TestFramework, project: &ConfigProject, changed: &Path) -> bool {
    // Vitest loaders can import any asset. Jest can narrow only with known extensions.
    if framework != TestFramework::Jest {
        return true;
    }
    is_module(project, changed)
}

pub(in crate::tests::configured_plan) fn is_module(
    project: &ConfigProject,
    changed: &Path,
) -> bool {
    let extensions = project.jest.as_ref().map(|jest| &jest.module_extensions);
    matches!(extensions, Some(ModuleExtensions::Unknown))
        || oxc_span::SourceType::from_path(changed).is_ok()
        || changed.extension().and_then(|ext| ext.to_str()).is_some_and(|ext| {
            matches!(ext, "json" | "node")
                || matches!(extensions, Some(ModuleExtensions::Known(list)) if list.iter().any(|candidate| candidate == ext))
        })
}

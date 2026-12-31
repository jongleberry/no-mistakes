use super::{ConfigProject, Path};
use no_mistakes_core::tests::TestFramework;
use no_mistakes_testing_engine::vitest_project_merge::ModuleExtensions;

pub fn candidate(framework: TestFramework, project: &ConfigProject, changed: &Path) -> bool {
    // Vitest loaders can import any asset. Jest can narrow only with known extensions.
    if framework != TestFramework::Jest {
        return true;
    }
    is_module(project, changed)
}

pub fn is_module(
    project: &ConfigProject,
    changed: &Path,
) -> bool {
    let extensions = project.jest.as_ref().map(|jest| &jest.module_extensions);
    matches!(extensions, Some(ModuleExtensions::Unknown))
        || no_mistakes_core::codebase::ts_source::is_oxc_source_path(changed)
        || changed.extension().and_then(|ext| ext.to_str()).is_some_and(|ext| {
            matches!(ext, "json" | "node")
                || matches!(extensions, Some(ModuleExtensions::Known(list)) if list.iter().any(|candidate| candidate == ext))
        })
}

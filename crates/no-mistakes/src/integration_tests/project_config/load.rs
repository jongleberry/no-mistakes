use super::{
    load_with_directory_policy, ConfigProject, DirectoryPolicy, Framework, Path, Result,
    StringOrList,
};

#[doc(hidden)]
pub fn load_projects(
    root: &Path,
    framework: Framework,
    configs: Option<&StringOrList>,
) -> Result<Vec<ConfigProject>> {
    load_projects_with_directories(root, framework, configs, &Default::default())
}

#[doc(hidden)]
pub fn load_projects_with_directories(
    root: &Path,
    framework: Framework,
    configs: Option<&StringOrList>,
    vitest_directories: &std::collections::BTreeMap<String, String>,
) -> Result<Vec<ConfigProject>> {
    let snapshot = crate::codebase::ts_source::VisiblePathSnapshot::new(root);
    let visible_paths = snapshot.paths_for(root);
    let tsconfig =
        crate::codebase::ts_resolver::resolve_tsconfig_from_visible(None, root, &visible_paths)?;
    let catalog = crate::codebase::ts_resolver::TsConfigCatalog::forced(root, tsconfig, None);
    load_with_directory_policy(
        root,
        framework,
        configs,
        &visible_paths,
        &catalog,
        DirectoryPolicy::Strict,
        vitest_directories,
    )
}

pub fn load_projects_from_visible_with_catalog(
    root: &Path,
    framework: Framework,
    configs: Option<&StringOrList>,
    visible_paths: &[std::path::PathBuf],
    tsconfig_catalog: &crate::codebase::ts_resolver::TsConfigCatalog,
) -> Result<Vec<ConfigProject>> {
    load_with_directory_policy(
        root,
        framework,
        configs,
        visible_paths,
        tsconfig_catalog,
        DirectoryPolicy::Strict,
        &Default::default(),
    )
}

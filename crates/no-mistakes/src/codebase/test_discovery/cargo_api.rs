#[doc(hidden)]
pub fn discover_cargo_tests_with_sources(root: &Path, config: &NoMistakesConfig, visible_paths: &[PathBuf], sources: &crate::codebase::ts_source::SourceStore) -> Result<DiscoveredTests> {
    let files = crate::codebase::ts_source::discover_files_from_visible(root, &config.filesystem.skip_directories, visible_paths);
    Ok(cargo_targets::CargoTargets::prepare(root, config, visible_paths, sources).discover(root, &files))
}

#[doc(hidden)]
pub fn discover_dotnet_tests_with_sources(
    root: &Path,
    config: &NoMistakesConfig,
    visible_paths: &[PathBuf],
    tsconfig: &crate::codebase::ts_resolver::TsConfig,
    sources: &crate::codebase::ts_source::SourceStore,
) -> Result<DiscoveredTests> {
    let dotnet =
        dotnet_projects::dotnet_targets_discovery_with_sources(root, config, visible_paths, sources);
    let mut discovered = discover_from_projects_from_visible(
        DiscoveryRequest::new(root, config, TestRunner::Dotnet, visible_paths, tsconfig),
        dotnet.projects,
        None,
    )?;
    discovered.warnings = dotnet.warnings;
    discovered.failed_projects = dotnet.failed_projects;
    Ok(discovered)
}

#[doc(hidden)]
pub fn discover_cargo_tests_with_sources(root: &Path, config: &NoMistakesConfig, visible_paths: &[PathBuf], sources: &crate::codebase::ts_source::SourceStore) -> Result<DiscoveredTests> {
    let files = crate::codebase::ts_source::discover_files_from_visible(root, &config.filesystem.skip_directories, visible_paths);
    Ok(cargo_targets::CargoTargets::prepare(root, config, visible_paths, sources).discover(root, &files))
}

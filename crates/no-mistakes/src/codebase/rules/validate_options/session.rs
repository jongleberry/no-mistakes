use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use std::path::Path;

#[doc(hidden)]
pub fn validate_rule_options_for_session(
    session: &crate::codebase::analysis_session::AnalysisSession,
    root: &Path,
    config_path: Option<&Path>,
    config: &NoMistakesConfig,
) -> Result<()> {
    use super::super::no_cross_package_relative_imports as relative_imports;

    if config.rule_configured(relative_imports::RULE_ID) {
        relative_imports::validate_options(root, config_path, config, &session.workspace(root))?;
    }
    if config.allow_shrink_check {
        let path = config
            .loaded_config_path
            .0
            .clone()
            .or_else(|| config_path.map(Path::to_path_buf))
            .unwrap_or_else(|| Path::new(".no-mistakes.yml").to_path_buf());
        let source = std::fs::read_to_string(&path).unwrap_or_default();
        let locations = crate::config::source_locations::ConfigLocations::parse(&source, &path);
        super::validate_rule_options(root, &path, config, &|key| {
            let line = locations.as_ref()?.line(key)?;
            Some((path.clone(), line))
        })?;
    }
    Ok(())
}

use crate::codebase::rules::no_mistakes_config::paths::{self, Kind};
use crate::config::source_locations::ConfigPath;
use crate::config::v2::NoMistakesConfig;
use no_mistakes_rules_quality::config_path_references::presets::{Extracted, PathMatch};
use no_mistakes_rules_quality::config_path_references::BaseDir;
use std::path::Path;

pub(super) fn reports_reference(
    origin: Option<&ConfigPath>,
    config: &NoMistakesConfig,
    source: &Path,
) -> bool {
    // Schema paths are collected without per-field origins. Recorded
    // provenance must not drop them from the root config file.
    let declared_here = origin
        .and_then(|origin| config.config_provenance.origin(origin))
        .is_some_and(|(path, _)| path == source);
    let root_config = origin.is_none()
        && !source
            .components()
            .any(|component| component.as_os_str() == ".no-mistakes");
    declared_here || root_config
}

/// Where `source` holds the value. A split config records the file of each value; one
/// from another file has no line in `source`. A single file needs no mapping.
fn local_path(origin: ConfigPath, config: &NoMistakesConfig, source: &Path) -> ConfigPath {
    match config.config_provenance.origin(&origin) {
        None => origin,
        Some((path, local)) if path == source => local,
        Some(_) => ConfigPath::default(),
    }
}

pub(crate) fn extract(config: &NoMistakesConfig, source: &Path) -> Vec<Extracted> {
    if !reports_reference(None, config, source) {
        return Vec::new();
    }
    paths::references(config, true)
        .into_iter()
        .map(|reference| Extracted {
            at: local_path(reference.origin.unwrap_or_default(), config, source),
            label: Some(reference.field),
            value: reference.value,
            matching: match (reference.kind, reference.glob) {
                (_, Some(glob)) => PathMatch::Glob(glob),
                (Kind::Glob, None) => PathMatch::PathOrGlob,
                (Kind::RepositoryFileGlob, None) => PathMatch::RepositoryFileGlob,
                _ => PathMatch::Path,
            },
            base_dir: BaseDir::Root,
        })
        .collect()
}

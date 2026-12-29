use anyhow::Result;
use std::path::{Path, PathBuf};

/// Load and validate the authored configuration using pre-discovered visible paths
/// and a caller-supplied document reader, returning its merged declared values.
pub fn declared_config_from_visible(
    root: &Path,
    cli_config: Option<&Path>,
    visible: &[PathBuf],
    read: impl Fn(&Path) -> Result<String>,
) -> Result<serde_json::Value> {
    let selection = super::select_config_from_visible(root, cli_config, visible)?;
    let documents = super::selection::read_documents(&selection, read)?;
    let (merged, provenance, deprecated) = super::fragments::merge_documents(root, &documents)?;
    if !documents.is_empty() {
        let mut config =
            super::fragment_validation::deserialize(merged.clone(), &provenance, &documents)?;
        config.config_provenance = provenance;
        super::aliases::mark_deprecated(&mut config, &deprecated);
        super::fragment_validation::finish(root, &mut config, &documents, &documents[0].path)?;
        super::selection::validate_checkout(root, &mut config, &documents)?;
    }
    Ok(serde_json::to_value(merged)?)
}

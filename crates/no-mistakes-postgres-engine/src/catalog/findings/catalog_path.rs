use anyhow::Result;
use std::fmt;

#[derive(Debug)]
pub struct MissingCatalogPath(String);

impl MissingCatalogPath {
    pub fn new(message: String) -> Self {
        Self(message)
    }
}

impl fmt::Display for MissingCatalogPath {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for MissingCatalogPath {}

pub fn require_catalog_path(rule_id: &str, path: &str) -> Result<()> {
    if path.trim().is_empty() {
        return Err(MissingCatalogPath::new(format!(
            "{rule_id} option schemaCatalogPath: required"
        ))
        .into());
    }
    Ok(())
}

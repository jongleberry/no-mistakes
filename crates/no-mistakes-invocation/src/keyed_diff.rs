use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum KeyFormat {
    #[serde(alias = "pnpm-lock")]
    Pnpm,
    #[serde(alias = "package-lock")]
    Npm,
    #[serde(alias = "cargo-lock")]
    Cargo,
    #[serde(alias = "yarn-lock")]
    Yarn,
    #[serde(alias = "bun-lock")]
    Bun,
    #[serde(alias = "swiftpm")]
    Swift,
    Nuget,
    Json,
    Strings,
    Xcstrings,
    Stringsdict,
    Resx,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct KeyOptions {
    pub format: KeyFormat,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub array: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id_field: Option<String>,
}

impl KeyOptions {
    pub fn validate(&self) -> Result<()> {
        match (&self.array, &self.id_field) {
            (None, None) => {}
            (Some(array), Some(id_field)) if self.format == KeyFormat::Json => {
                ensure!(!array.is_empty(), "JSON array path must be nonempty");
                ensure!(!id_field.is_empty(), "JSON array ID field must be nonempty");
            }
            _ => anyhow::bail!("array and idField must be supplied together and require JSON"),
        }
        Ok(())
    }
}

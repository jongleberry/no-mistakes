use serde::{Deserialize, Serialize};

/// Declares which input files a code generator reads and which files it writes.
#[derive(Debug, Clone, Deserialize, Serialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct GeneratedSourceConfig {
    /// Optional unique label for this generator mapping.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Repository-relative input files or globs (schemas, specs, generator configs).
    pub inputs: Vec<String>,
    /// Repository-relative generated output files or globs.
    pub outputs: Vec<String>,
}

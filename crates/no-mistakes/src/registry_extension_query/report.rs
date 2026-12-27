use serde::Serialize;

/// The import backing a registry entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EntryImport {
    pub specifier: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub symbol: Option<String>,
    pub local: String,
    pub kind: String,
}

/// One existing registry entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryEntry {
    pub line: usize,
    #[serde(skip_serializing_if = "Option::is_none", rename = "import")]
    pub entry_import: Option<EntryImport>,
    pub call_shape: String,
}

/// The full `registry-extension` report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryExtensionReport {
    pub registry_file: String,
    pub pattern_kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub registrant: Option<String>,
    pub confidence: String,
    pub entries: Vec<RegistryEntry>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub template: Option<String>,
    pub notes: Vec<String>,
}

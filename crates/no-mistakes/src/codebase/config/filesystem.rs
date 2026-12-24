use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FilesystemConfig {
    #[serde(default)]
    pub skip_directories: Vec<String>,
    /// The entries of `skip_directories` that came from `.gitignore`.
    #[serde(skip)]
    pub gitignore_directories: Vec<String>,
}

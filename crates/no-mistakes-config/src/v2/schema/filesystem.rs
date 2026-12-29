use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize, Default, PartialEq)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct FilesystemConfig {
    pub skip_directories: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub skip_files: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_file_size: Option<u64>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub skip_minified: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub follow_build_output: bool,
}

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize, Default, PartialEq)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct TestPlanJsonAsset {
    pub record_key: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub key_join: Vec<JsonKeyJoin>,
    pub accessors: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct JsonKeyJoin {
    pub file: String,
    pub record_key: String,
    pub select: String,
}

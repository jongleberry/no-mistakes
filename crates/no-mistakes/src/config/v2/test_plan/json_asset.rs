use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize, Default, PartialEq)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct TestPlanJsonAsset {
    pub record_key: Option<String>,
    pub accessors: Vec<String>,
}

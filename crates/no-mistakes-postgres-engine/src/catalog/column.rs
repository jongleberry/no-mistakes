use super::model::GeneratedKind;
use serde::Deserialize;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogColumn {
    pub name: String,
    pub data_type: String,
    pub uncertain_type_owner: bool,
    pub nullable: bool,
    pub default_expression: Option<String>,
    pub generated: Option<GeneratedKind>,
    pub generated_expression: Option<String>,
    pub identity: Option<String>,
    pub comment: Option<String>,
    pub ordinal_position: u32,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SnapshotColumn {
    /// Required: a missing type must fail the load rather than become `""`.
    pub(super) data_type: String,
    #[serde(skip)]
    pub(super) uncertain_type_owner: bool,
    #[serde(default)]
    pub(super) nullable: bool,
    #[serde(default)]
    pub(super) default_expression: Option<String>,
    #[serde(default)]
    pub(super) generated: Option<String>,
    #[serde(default)]
    pub(super) generated_expression: Option<String>,
    #[serde(default)]
    pub(super) identity: Option<String>,
    #[serde(default)]
    pub(super) comment: Option<String>,
    #[serde(default)]
    pub(super) ordinal_position: u32,
}

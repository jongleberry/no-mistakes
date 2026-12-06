use super::model::SchemaProvenance;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct SchemaFunctionKey {
    pub schema: String,
    pub name: String,
    pub argument_types: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchemaFunction {
    #[serde(default)]
    pub(crate) type_dependencies: BTreeSet<(String, String)>,
    #[serde(default)]
    pub(crate) function_dependencies: BTreeSet<SchemaFunctionKey>,
    #[serde(default)]
    pub(crate) relation_dependencies: SchemaFunctionRelations,
    #[serde(default)]
    pub(crate) function_call_candidates: BTreeSet<super::SqlQualifiedName>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) function_calls_incomplete: bool,
    #[serde(default)]
    pub(crate) identity_uncertain: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) definition_stale: bool,
    pub definition: String,
    pub arguments: Vec<SchemaFunctionArgument>,
    pub body: Option<String>,
    pub language: Option<String>,
    pub returns_set: bool,
    pub comment: Option<String>,
    pub provenance: SchemaProvenance,
}

impl SchemaFunction {
    pub fn has_proven_identity(&self) -> bool {
        !self.identity_uncertain
    }

    pub fn has_proven_definition(&self) -> bool {
        self.has_proven_identity() && !self.definition_stale
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct SchemaFunctionRelations {
    pub(crate) exact: BTreeSet<(String, String)>,
    pub(crate) candidates: BTreeSet<super::SqlQualifiedName>,
    pub(crate) incomplete: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchemaFunctionArgument {
    pub name: Option<String>,
    pub mode: Option<String>,
    pub data_type: String,
    pub enum_type: Option<(String, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchemaEnum {
    pub values: Vec<String>,
    #[serde(default)]
    pub(crate) values_uncertain: bool,
    pub comment: Option<String>,
    pub provenance: SchemaProvenance,
}

impl SchemaEnum {
    pub fn has_proven_values(&self) -> bool {
        !self.values_uncertain
    }
}

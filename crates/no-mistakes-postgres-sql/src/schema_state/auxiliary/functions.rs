use super::super::SqlQualifiedName;
use super::SchemaProvenance;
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
    #[serde(skip)]
    pub(crate) volatile: bool,
    #[serde(default)]
    pub(crate) type_dependencies: BTreeSet<(String, String)>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub(crate) type_candidates: BTreeSet<SqlQualifiedName>,
    #[serde(default)]
    pub(crate) function_dependencies: BTreeSet<SchemaFunctionKey>,
    #[serde(default)]
    pub(crate) relation_dependencies: SchemaFunctionRelations,
    #[serde(default)]
    pub(crate) function_call_candidates: BTreeSet<SqlQualifiedName>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) function_calls_incomplete: bool,
    #[serde(default)]
    pub(crate) identity_uncertain: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) definition_stale: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) signature_type_identities: Vec<Option<(String, String)>>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub(crate) defaulted_inputs: usize,
    pub definition: String,
    pub arguments: Vec<SchemaFunctionArgument>,
    pub body: Option<String>,
    pub language: Option<String>,
    pub returns_set: bool,
    pub comment: Option<String>,
    pub provenance: SchemaProvenance,
}

fn is_zero(value: &usize) -> bool {
    *value == 0
}

impl SchemaFunction {
    pub(crate) fn has_variadic_input(&self) -> bool {
        self.arguments.iter().any(|arg| {
            arg.mode
                .as_deref()
                .is_some_and(|mode| mode.eq_ignore_ascii_case("VARIADIC"))
        })
    }

    pub fn has_proven_identity(&self) -> bool {
        !self.identity_uncertain
    }

    pub fn has_proven_definition(&self) -> bool {
        self.has_proven_identity() && !self.definition_stale
    }

    #[doc(hidden)]
    pub fn signature_type_identities(&self) -> &[Option<(String, String)>] {
        &self.signature_type_identities
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct SchemaFunctionRelations {
    pub(crate) exact: BTreeSet<(String, String)>,
    pub(crate) candidates: BTreeSet<SqlQualifiedName>,
    pub(crate) incomplete: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchemaFunctionArgument {
    pub name: Option<String>,
    pub mode: Option<String>,
    pub data_type: String,
    pub enum_type: Option<(String, String)>,
}

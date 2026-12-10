use super::model::SchemaProvenance;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub(crate) mod view_calls;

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
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub(crate) type_candidates: BTreeSet<super::SqlQualifiedName>,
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
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) signature_type_identities: Vec<Option<(String, String)>>,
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

    #[doc(hidden)]
    pub fn signature_type_identities(&self) -> &[Option<(String, String)>] {
        &self.signature_type_identities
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchemaView {
    pub definition: String,
    pub dependencies: BTreeSet<(String, String)>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub(crate) regclass_dependencies: BTreeSet<(String, String)>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub(crate) row_type_dependencies: BTreeSet<(String, String)>,
    pub(crate) direct_columns: Option<BTreeSet<String>>,
    #[serde(default)]
    pub(crate) type_dependencies: BTreeSet<(String, String)>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub(crate) type_candidates: BTreeSet<super::SqlQualifiedName>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) type_candidate_search_path: Option<Vec<String>>,
    #[serde(default)]
    pub(crate) definition_stale: bool,
    #[serde(default)]
    pub(crate) possibly_removed: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) identity_uncertain: bool,
    pub function_candidates: BTreeSet<SchemaFunctionKey>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) unbound_function_signature: Option<super::SqlQualifiedName>,
    #[serde(default)]
    pub(crate) function_call_candidates: BTreeSet<super::SqlQualifiedName>,
    #[serde(default)]
    pub(crate) function_dependencies: BTreeSet<SchemaFunctionKey>,
    pub dependencies_complete: bool,
}

impl SchemaView {
    pub(crate) fn has_proven_identity(&self) -> bool {
        self.has_proven_presence() && !self.identity_uncertain
    }

    /// Direct source column names, including renames bound by replay.
    pub fn direct_column_reads(&self) -> Option<&BTreeSet<String>> {
        self.direct_columns.as_ref()
    }

    pub fn has_proven_presence(&self) -> bool {
        !self.possibly_removed
    }

    pub fn has_proven_definition(&self) -> bool {
        self.dependencies_complete && !self.definition_stale && !self.possibly_removed
    }

    pub fn definition_gap(&self) -> Option<String> {
        if self.has_proven_definition() {
            return None;
        }
        if !self.dependencies_complete {
            return Some("unresolved relation or object reference".into());
        }
        if let Some(call) = self.unbound_function_signature.as_ref().or_else(|| {
            view_calls::unbound_call(&self.function_call_candidates, &self.function_candidates)
        }) {
            return Some(view_calls::unbound_call_message(call));
        }
        Some("view definition could not be bound or preserved during replay".into())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SchemaTriggerMode {
    Origin,
    Disabled,
    Replica,
    Always,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchemaTrigger {
    pub(crate) ast: Box<sqlparser::ast::CreateTrigger>,
    pub definition: String,
    pub mode: SchemaTriggerMode,
    pub function: SchemaFunctionKey,
    pub referenced_table: Option<(String, String)>,
    pub row_level: bool,
    pub inherited_from: Option<(String, String)>,
    pub comment: Option<String>,
    pub provenance: SchemaProvenance,
}

impl SchemaTrigger {
    /// The trigger definition with bound relation and routine names.
    pub fn syntax(&self) -> &sqlparser::ast::CreateTrigger {
        &self.ast
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SchemaPolicyCommand {
    All,
    Select,
    Insert,
    Update,
    Delete,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchemaPolicy {
    pub(crate) using_ast: Option<Box<sqlparser::ast::Expr>>,
    pub(crate) check_ast: Option<Box<sqlparser::ast::Expr>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) using_provenance: Option<SchemaProvenance>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) check_provenance: Option<SchemaProvenance>,
    pub command: SchemaPolicyCommand,
    pub permissive: bool,
    pub roles: Vec<String>,
    pub using: Option<String>,
    pub with_check: Option<String>,
    pub comment: Option<String>,
    pub provenance: SchemaProvenance,
}

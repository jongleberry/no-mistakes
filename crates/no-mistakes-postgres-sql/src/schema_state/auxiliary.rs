use super::model::SchemaProvenance;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
mod conditional_rename;
mod functions;
pub(crate) mod view_calls;
pub use conditional_rename::ConditionalRename;
pub(crate) use functions::SchemaFunctionRelations;
pub use functions::{SchemaFunction, SchemaFunctionArgument, SchemaFunctionKey};
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchemaEnum {
    pub values: Vec<String>,
    #[serde(default)]
    pub(crate) values_uncertain: bool,
    #[serde(skip)]
    pub(crate) possibly_dropped: bool,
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
    /// Original identity creation, which can precede a replacement definition.
    #[serde(skip)]
    pub(crate) creation_step: Option<usize>,
    // The original binding still drives replay. Only observed reads can select a rename.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub(crate) conditional_renames: BTreeSet<ConditionalRename>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub natural_join_columns: Option<BTreeSet<String>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub natural_filter_owners: BTreeMap<String, (String, String)>,
    // A possible expansion is evidence for catalog comparison only, never a binding.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) wildcard_layout: Option<(String, String, Vec<String>)>,
    pub definition: String,
    pub dependencies: BTreeSet<(String, String)>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub(crate) unresolved_relations: BTreeSet<super::SqlQualifiedName>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) unresolved_source_path: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) unresolved_source_path_limits: BTreeMap<String, usize>,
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
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) grouping_unproven: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) unsupported_grouping: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) unavailable_wildcard: Option<String>,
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

    /// Authored source names replay could not bind to a relation.
    pub fn unresolved_relations(&self) -> &BTreeSet<super::SqlQualifiedName> {
        &self.unresolved_relations
    }

    /// Effective creation-time path for unresolved unqualified sources.
    pub fn unresolved_source_path(&self) -> Option<&[String]> {
        self.unresolved_source_path.as_deref()
    }

    /// Creation-time path through the first definite binding for this source.
    pub fn unresolved_source_path_for(&self, name: &str) -> Option<&[String]> {
        let path = self.unresolved_source_path()?;
        let limits = &self.unresolved_source_path_limits;
        let end = limits.get(name).copied().unwrap_or(path.len());
        path.get(..end)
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
        let unbound_call = self.unbound_function_signature.as_ref().or_else(|| {
            view_calls::unbound_call(&self.function_call_candidates, &self.function_candidates)
        });
        let reason = match &self.unavailable_wildcard {
            Some(item) => Some(format!(
                "cannot prove ordered source columns for wildcard {item}"
            )),
            None if !self.dependencies_complete => {
                Some("unresolved relation or object reference".into())
            }
            None => None,
        };
        match (reason, unbound_call.map(view_calls::unbound_call_message)) {
            (Some(reason), Some(call)) => return Some(format!("{reason}, {call}")),
            (Some(reason), None) | (None, Some(reason)) => return Some(reason),
            (None, None) => {}
        }
        if self.grouping_unproven {
            return Some("declared view columns may change GROUP BY binding".into());
        }
        if self.unsupported_grouping {
            return Some("unsupported GROUP BY expression during view output relabeling".into());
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

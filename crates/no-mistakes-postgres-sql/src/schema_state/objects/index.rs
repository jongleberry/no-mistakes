use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchemaIndex {
    /// Sole application namespace on the declaration's operator lookup path.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub operator_schema: Option<String>,
    #[serde(skip)]
    pub(crate) name_uncertain: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) attachment_unknown: bool,
    #[doc(hidden)]
    #[serde(default)]
    pub creation_order: usize,
    pub name: String,
    pub access_method: String,
    pub unique: bool,
    pub primary: bool,
    pub constraint_backed: bool,
    #[serde(skip)]
    pub(crate) needs_explicit_validation: bool,
    pub immediate: bool,
    pub keys: Vec<SchemaIndexKey>,
    pub include_columns: Vec<String>,
    pub predicate: Option<String>,
    /// Numeric aliases proven to bind to pg_catalog when the index was declared.
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    pub catalog_numeric_aliases: std::collections::BTreeSet<String>,
    pub definition: String,
    #[serde(default)]
    pub comment: Option<String>,
    #[serde(default)]
    pub comment_provenance: Option<super::SchemaProvenance>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ast: Option<Box<sqlparser::ast::CreateIndex>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) domain_casts: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub partition_of: Option<(String, String, String)>,
    #[serde(default = "super::locally_defined")]
    pub proven: bool,
    pub provenance: super::SchemaProvenance,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchemaIndexKey {
    pub column: Option<String>,
    pub expression: String,
    pub opclass: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collation: Option<String>,
    pub descending: bool,
    pub nulls_first: bool,
    pub ordering_supported: bool,
}

impl SchemaIndex {
    /// A known definition can still have an unresolved parent index.
    pub fn attached_partition(&self) -> Option<bool> {
        if self.partition_of.is_some() {
            Some(true)
        } else {
            (!self.attachment_unknown).then_some(false)
        }
    }
}

use super::auxiliary::{SchemaPolicy, SchemaTrigger, SchemaView};
use super::model::{
    RelationCoverage, SchemaGeneratedKind, SchemaIdentityKind, SchemaProvenance, SchemaRelationKind,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchemaRelation {
    pub schema: String,
    pub name: String,
    pub kind: SchemaRelationKind,
    pub temporary: bool,
    pub partition_of: Option<(String, String)>,
    #[serde(default)]
    pub partition_default: bool,
    pub inherited_from: Vec<(String, String)>,
    pub partition_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) partition_key_ast: Option<Box<sqlparser::ast::Expr>>,
    pub comment: Option<String>,
    pub comment_provenance: Option<SchemaProvenance>,
    pub columns: Vec<SchemaColumn>,
    pub primary_key: Option<SchemaPrimaryKey>,
    pub unique_constraints: BTreeMap<String, SchemaUniqueConstraint>,
    pub foreign_keys: BTreeMap<String, SchemaForeignKey>,
    pub check_constraints: BTreeMap<String, SchemaCheckConstraint>,
    pub indexes: BTreeMap<String, SchemaIndex>,
    #[serde(default)]
    pub view: Option<SchemaView>,
    #[serde(default)]
    pub triggers: BTreeMap<String, SchemaTrigger>,
    #[serde(default)]
    pub policies: BTreeMap<String, SchemaPolicy>,
    #[serde(default)]
    pub row_security_enabled: bool,
    #[serde(default)]
    pub row_security_forced: bool,
    pub coverage: RelationCoverage,
    pub provenance: SchemaProvenance,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchemaColumn {
    pub name: String,
    pub data_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enum_type: Option<(String, String)>,
    pub nullable: bool,
    #[serde(default)]
    pub(crate) local_not_null: bool,
    #[serde(default)]
    pub(crate) not_null_no_inherit: bool,
    pub default_expression: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) default_ast: Option<Box<sqlparser::ast::Expr>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) default_provenance: Option<SchemaProvenance>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) default_sequence: Option<(String, String)>,
    pub generated: Option<SchemaGeneratedKind>,
    pub generated_expression: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generated_ast: Option<Box<sqlparser::ast::Expr>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) generated_provenance: Option<SchemaProvenance>,
    #[serde(default = "locally_defined")]
    pub local: bool,
    #[serde(default)]
    pub inheritance_count: usize,
    pub identity: Option<SchemaIdentityKind>,
    pub comment: Option<String>,
    pub comment_provenance: Option<SchemaProvenance>,
    pub provenance: SchemaProvenance,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchemaPrimaryKey {
    pub name: String,
    pub columns: Vec<String>,
    pub provenance: SchemaProvenance,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchemaUniqueConstraint {
    pub name: String,
    pub columns: Vec<String>,
    pub provenance: SchemaProvenance,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchemaForeignKey {
    pub name: String,
    pub columns: Vec<String>,
    pub referenced_schema: String,
    pub referenced_table: String,
    pub referenced_columns: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) match_kind: Option<sqlparser::ast::ConstraintReferenceMatchKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub partition_of: Option<(String, String, String)>,
    pub on_delete: String,
    pub on_update: String,
    pub validated: bool,
    pub deferrable: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub initially_deferred: bool,
    pub provenance: SchemaProvenance,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchemaCheckConstraint {
    pub name: String,
    pub definition: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expression: Option<Box<sqlparser::ast::Expr>>,
    #[serde(default)]
    pub no_inherit: bool,
    #[serde(default = "locally_defined")]
    pub local: bool,
    #[serde(default)]
    pub inheritance_count: usize,
    pub validated: bool,
    pub provenance: SchemaProvenance,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) expression_provenance: Option<SchemaProvenance>,
}

impl SchemaCheckConstraint {
    pub(super) fn copy_at(&self, provenance: &SchemaProvenance) -> Self {
        let mut copy = self.clone();
        copy.expression_provenance = Some(self.binding_provenance().clone());
        copy.provenance = provenance.clone();
        copy
    }

    pub(super) fn binding_provenance(&self) -> &SchemaProvenance {
        self.expression_provenance
            .as_ref()
            .unwrap_or(&self.provenance)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchemaIndex {
    #[doc(hidden)]
    #[serde(default)]
    pub creation_order: usize,
    pub name: String,
    pub access_method: String,
    pub unique: bool,
    pub primary: bool,
    pub constraint_backed: bool,
    pub immediate: bool,
    pub keys: Vec<SchemaIndexKey>,
    pub include_columns: Vec<String>,
    pub predicate: Option<String>,
    pub definition: String,
    #[serde(default)]
    pub comment: Option<String>,
    #[serde(default)]
    pub comment_provenance: Option<SchemaProvenance>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ast: Option<Box<sqlparser::ast::CreateIndex>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub partition_of: Option<(String, String, String)>,
    pub provenance: SchemaProvenance,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchemaIndexKey {
    pub column: Option<String>,
    pub expression: String,
    pub opclass: Option<String>,
    pub descending: bool,
    pub nulls_first: bool,
    pub ordering_supported: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchemaSequence {
    pub schema: String,
    pub name: String,
    pub owned_by: Option<(String, String, String)>,
    #[serde(default)]
    pub comment: Option<String>,
    #[serde(default)]
    pub comment_provenance: Option<SchemaProvenance>,
    pub provenance: SchemaProvenance,
}

fn locally_defined() -> bool {
    true
}

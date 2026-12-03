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
    pub inherited_from: Vec<(String, String)>,
    pub partition_key: Option<String>,
    pub comment: Option<String>,
    pub comment_provenance: Option<SchemaProvenance>,
    pub columns: Vec<SchemaColumn>,
    pub primary_key: Option<SchemaPrimaryKey>,
    pub unique_constraints: BTreeMap<String, SchemaUniqueConstraint>,
    pub foreign_keys: BTreeMap<String, SchemaForeignKey>,
    pub check_constraints: BTreeMap<String, SchemaCheckConstraint>,
    pub indexes: BTreeMap<String, SchemaIndex>,
    pub coverage: RelationCoverage,
    pub provenance: SchemaProvenance,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchemaColumn {
    pub name: String,
    pub data_type: String,
    pub nullable: bool,
    pub default_expression: Option<String>,
    pub generated: Option<SchemaGeneratedKind>,
    pub generated_expression: Option<String>,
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
    pub on_delete: String,
    pub on_update: String,
    pub validated: bool,
    pub deferrable: bool,
    pub provenance: SchemaProvenance,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchemaCheckConstraint {
    pub name: String,
    pub definition: String,
    pub validated: bool,
    pub provenance: SchemaProvenance,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchemaIndex {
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
    pub provenance: SchemaProvenance,
}

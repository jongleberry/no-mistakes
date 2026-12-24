mod column;
mod partition_rename;
mod replacements;
pub use column::{ColumnTypeUncertainty, PossibleTypeSchemas, SchemaColumn};
pub use replacements::PartitionParent;
pub(crate) use replacements::{InheritanceParentCandidates, PossibleTableReplacement};

use super::auxiliary::{SchemaPolicy, SchemaTrigger, SchemaView};
use super::model::{
    RelationCoverage, SchemaCoverageCategory, SchemaProvenance, SchemaRelationKind,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
mod index;
pub use index::{SchemaIndex, SchemaIndexKey};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchemaRelation {
    pub schema: String,
    pub name: String,
    pub kind: SchemaRelationKind,
    #[serde(skip)]
    pub(crate) foreign_server: Option<String>,
    #[serde(skip)]
    pub(crate) partition_rename: Option<partition_rename::PartitionRename>,
    pub temporary: bool,
    pub partition_of: Option<(String, String)>,
    /// The authored partition link names a parent outside replay evidence.
    #[serde(skip)]
    pub(crate) unresolved_partition_parent: Option<super::SqlQualifiedName>,
    #[serde(default)]
    pub partition_default: bool,
    pub inherited_from: Vec<(String, String)>,
    #[serde(skip)]
    pub(crate) possibly_absent: bool,
    #[serde(skip)]
    pub(crate) possible_replacements: Vec<PossibleTableReplacement>,
    #[serde(skip)]
    pub(crate) replacement_only: bool,
    pub partition_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) partition_key_ast: Option<Box<sqlparser::ast::Expr>>,
    /// A possible temporary shadow can divert an unqualified COMMENT.
    #[serde(skip)]
    pub comment_uncertain: bool,
    pub comment: Option<String>,
    pub comment_provenance: Option<SchemaProvenance>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub table_comment_removed_at: Option<SchemaProvenance>,
    pub columns: Vec<SchemaColumn>,
    pub primary_key: Option<SchemaPrimaryKey>,
    pub unique_constraints: BTreeMap<String, SchemaUniqueConstraint>,
    pub foreign_keys: BTreeMap<String, SchemaForeignKey>,
    pub check_constraints: BTreeMap<String, SchemaCheckConstraint>,
    pub indexes: BTreeMap<String, SchemaIndex>,
    /// Indexes that a statement removed while the table stayed, with that statement.
    #[serde(skip)]
    pub removed_indexes: Vec<(SchemaIndex, SchemaProvenance)>,
    #[serde(default)]
    pub view: Option<SchemaView>,
    #[serde(default)]
    pub triggers: BTreeMap<String, SchemaTrigger>,
    #[serde(default)]
    pub policies: BTreeMap<String, SchemaPolicy>,
    #[serde(default)]
    pub row_security_enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub row_security_provenance: Option<SchemaProvenance>,
    #[serde(default)]
    pub row_security_forced: bool,
    pub coverage: RelationCoverage,
    pub provenance: SchemaProvenance,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchemaPrimaryKey {
    pub name: String,
    pub columns: Vec<String>,
    pub provenance: SchemaProvenance,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) uncertain_name_base: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) possible_names: Option<BTreeSet<String>>,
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
    #[serde(skip)]
    pub(crate) implicit_primary: bool,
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
    /// Operators bind when the CHECK is declared, even for later validation.
    #[serde(skip)]
    pub(crate) catalog_first: bool,
    /// A possible cascade cannot prove this CHECK still enforces its predicate.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) possibly_dropped: bool,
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
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) domain_casts: BTreeMap<String, String>,
}

impl super::RelationCoverage {
    /// Later opaque mutations can also introduce checks, invalidating this exception.
    pub fn only_possible_check_drops(&self) -> bool {
        self.constraints.allows_only_removal() && !self.constraints.is_mutation_unknown()
    }
}

impl SchemaCheckConstraint {
    pub fn is_proven(&self, coverage: &super::RelationCoverage) -> bool {
        !self.possibly_dropped
            && (coverage.non_primary_constraints_proven() || coverage.only_possible_check_drops())
    }

    pub(super) fn copy_at(&self, provenance: &SchemaProvenance) -> Self {
        let mut copy = self.clone();
        copy.expression_provenance = Some(self.binding_provenance().clone());
        copy.provenance = provenance.clone();
        copy
    }

    pub fn binding_provenance(&self) -> &SchemaProvenance {
        self.expression_provenance
            .as_ref()
            .unwrap_or(&self.provenance)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchemaSequence {
    #[serde(skip)]
    pub(crate) possible_owners: Vec<Option<(String, String, String)>>,
    #[serde(skip)]
    pub(crate) name_uncertain: bool,
    pub schema: String,
    pub name: String,
    pub owned_by: Option<(String, String, String)>,
    #[serde(default)]
    pub comment: Option<String>,
    #[serde(default)]
    pub comment_provenance: Option<SchemaProvenance>,
    pub provenance: SchemaProvenance,
}

pub(super) fn locally_defined() -> bool {
    true
}

impl SchemaRelation {
    /// A removal is a definitive write even though no comment remains.
    pub fn table_comment_origin(&self) -> &SchemaProvenance {
        self.comment_provenance
            .as_ref()
            .or(self.table_comment_removed_at.as_ref())
            .unwrap_or(&self.provenance)
    }
}

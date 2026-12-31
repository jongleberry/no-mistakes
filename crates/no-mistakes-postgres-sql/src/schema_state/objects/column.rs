use super::{locally_defined, SchemaRelation};
use crate::schema_state::model::{
    RelationCoverage, SchemaGeneratedKind, SchemaIdentityKind, SchemaProvenance,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchemaColumn {
    #[serde(skip)]
    pub collation: Option<String>,
    /// Statement that bound this type, independent of later column changes.
    #[serde(skip)]
    pub statement_step: Option<usize>,
    pub name: String,
    pub data_type: String,
    /// The display spelling alone cannot distinguish a row type named text.
    #[serde(skip)]
    pub(crate) catalog_text: bool,
    /// True when the column type is proven to resolve to a pg_catalog built-in type.
    #[serde(skip)]
    pub(crate) catalog_builtin: bool,
    /// Proven relation row type identity bound at column declaration time.
    #[serde(skip)]
    pub(crate) row_type: Option<(String, String)>,
    /// The bracket spelling of a confirmed pg_catalog array alias.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub catalog_array: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enum_type: Option<(String, String)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub domain_type: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) generated_domain_casts: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub type_uncertainty: Option<ColumnTypeUncertainty>,
    /// The latest change to the type, column name or owning relation identity.
    #[serde(skip)]
    pub last_binding_change: Option<Box<SchemaProvenance>>,
    pub nullable: bool,
    #[serde(default)]
    pub(crate) local_not_null: bool,
    #[serde(default)]
    pub(crate) not_null_no_inherit: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) not_null_name: Option<String>,
    pub default_expression: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) default_ast: Option<Box<sqlparser::ast::Expr>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) default_domain_casts: BTreeMap<String, String>,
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
    #[serde(skip)]
    pub(crate) possibly_displaced: bool,
    /// Copied from a table whose column list was unproven, so the type can be out of date.
    #[serde(skip)]
    pub(crate) copied_from_gap: bool,
    /// A conditional COMMENT can invalidate this facet without changing siblings.
    #[serde(skip)]
    pub comment_uncertain: Option<Box<SchemaProvenance>>,
    pub comment: Option<String>,
    pub comment_provenance: Option<SchemaProvenance>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) comment_removed_at: Option<SchemaProvenance>,
    pub provenance: SchemaProvenance,
}

impl SchemaRelation {
    /// Columns whose presence is established by replay, excluding columns copied from a table with an unproven column list.
    pub fn columns_known_to_replay(&self) -> impl Iterator<Item = (usize, &SchemaColumn)> {
        let columns = self.columns.iter().enumerate();
        columns.filter(|(_, column)| !column.copied_from_gap)
    }
}

impl SchemaColumn {
    /// This column as another table takes it over from the table with `source` coverage.
    pub(crate) fn copied(&self, source: &RelationCoverage) -> Self {
        let mut column = self.clone();
        column.copied_from_gap |= !source.columns.is_proven();
        column
    }

    pub(crate) fn bind_copy(&mut self, site: &SchemaProvenance) {
        self.provenance = site.clone();
        self.last_binding_change = None;
    }

    pub fn catalog_data_type(&self) -> &str {
        self.catalog_array.as_deref().unwrap_or(&self.data_type)
    }

    pub(crate) fn same_replay_type(&self, other: &Self) -> bool {
        if self.catalog_array.is_some() || other.catalog_array.is_some() {
            return (self.catalog_array.is_some() || self.catalog_builtin)
                && (other.catalog_array.is_some() || other.catalog_builtin)
                && self.catalog_data_type() == other.catalog_data_type();
        }
        self.data_type == other.data_type
    }

    pub(crate) fn merge_local_type(&mut self, local: &Self) -> bool {
        if !self.same_replay_type(local) {
            return false;
        }
        // Exact policies use the child's declaration, including its array alias.
        self.data_type.clone_from(&local.data_type);
        self.catalog_array.clone_from(&local.catalog_array);
        self.catalog_builtin = local.catalog_builtin;
        self.copied_from_gap &= local.copied_from_gap;
        true
    }

    /// Provenance for the current comment or an explicit removal.
    pub fn authored_comment_at(&self) -> Option<&SchemaProvenance> {
        self.comment_provenance
            .as_ref()
            .or(self.comment_removed_at.as_ref())
    }
}

/// The authored location and possible namespaces of a type whose binding replay cannot prove.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColumnTypeUncertainty {
    pub origin: SchemaProvenance,
    pub possible_schemas: PossibleTypeSchemas,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PossibleTypeSchemas {
    /// Earlier application namespaces and the namespace of the replayed enum.
    ShadowedEnum(Vec<String>),
    /// No type spelling exists for an implicit Django key or its references.
    UnknownKey,
    /// The declaration's explicit path, or an unknown role-dependent default.
    Unresolved(Option<Vec<String>>),
}

impl PossibleTypeSchemas {
    pub fn shadowed_enum(&self) -> Option<&[String]> {
        match self {
            Self::ShadowedEnum(schemas) => Some(schemas),
            Self::UnknownKey | Self::Unresolved(_) => None,
        }
    }
}

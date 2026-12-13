use serde::{Deserialize, Serialize};

mod coverage;
mod provenance;
pub use coverage::RelationCoverage;
pub use provenance::SchemaProvenance;
mod relation_kinds;
pub use relation_kinds::{SchemaGeneratedKind, SchemaIdentityKind, SchemaRelationKind};

/// Independent coverage categories tracked per relation in `SchemaState`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SchemaCoverageCategory {
    Columns,
    Constraints,
    Indexes,
    Triggers,
    Partitions,
    Rls,
    TableComments,
    ColumnComments,
}

impl SchemaCoverageCategory {
    pub const ALL: [Self; 8] = [
        Self::Columns,
        Self::Constraints,
        Self::Indexes,
        Self::Triggers,
        Self::Partitions,
        Self::Rls,
        Self::TableComments,
        Self::ColumnComments,
    ];
}

/// Completeness of one category on one relation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CategoryCoverage {
    Proven,
    Unknown {
        reason: String,
        file: String,
        line: usize,
        /// The recorded edges may disappear, and no new edge is possible.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        removal_only: bool,
        #[serde(skip)]
        children_only: bool,
        #[serde(skip)]
        replay_step: Option<usize>,
        /// Opaque-mutation invalidated; additive inventory gaps leave it unset.
        #[serde(default)]
        mutation: bool,
    },
}

impl CategoryCoverage {
    pub fn is_proven(&self) -> bool {
        matches!(self, Self::Proven)
    }

    /// A conditional child creation keeps the relation's own partition key and parent links.
    pub fn has_proven_partition_links(&self) -> bool {
        self.is_proven()
            || matches!(
                self,
                Self::Unknown {
                    children_only: true,
                    ..
                }
            )
    }

    pub fn allows_only_removal(&self) -> bool {
        matches!(
            self,
            Self::Unknown {
                removal_only: true,
                ..
            }
        )
    }

    /// Whether opaque mutation invalidated the evidence rather than an additive gap.
    pub fn is_mutation_unknown(&self) -> bool {
        matches!(self, Self::Unknown { mutation: true, .. })
    }
}

/// One opaque statement recorded during replay so rules can emit one finding per statement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpaqueSchemaStatement {
    pub file: String,
    pub line: usize,
    pub reason: String,
    pub target: Option<(String, String)>,
    pub categories: Vec<SchemaCoverageCategory>,
    #[serde(skip)]
    pub replay_step: Option<usize>,
    /// The typed relation coverage already describes evidence for the other catalog checks.
    #[serde(skip)]
    pub query_catalog_only: bool,
    #[serde(skip)]
    pub(crate) preserves_namespace: bool,
}

use serde::{Deserialize, Serialize};

mod coverage;
pub(super) mod harmless;
mod provenance;
pub use coverage::RelationCoverage;
pub use provenance::OverloadDeclaration;
pub use provenance::{ComparisonOperand, ComparisonOverload, SchemaProvenance, VarcharBinding};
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
    #[serde(skip)]
    pub view_kind: Option<SchemaRelationKind>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct CommentTarget {
    pub last: usize,
    pub qualified: Option<usize>,
}

impl OpaqueSchemaStatement {
    pub(super) fn comments_only(&self) -> bool {
        use SchemaCoverageCategory::{ColumnComments, TableComments};
        !self.categories.is_empty()
            && self
                .categories
                .iter()
                .all(|cat| matches!(cat, TableComments | ColumnComments))
    }
}

impl super::SchemaState {
    pub(super) fn record_opaque_statement(&mut self, statement: OpaqueSchemaStatement) {
        if statement.comments_only() {
            self.comment_only_gaps += 1;
        } else {
            self.fresh_type_schemas.clear();
        }
        self.opaque_statements.push(statement);
    }

    /// A comment cannot have targeted a schema created later in replay.
    pub fn comment_predates_schema(&self, gap: &OpaqueSchemaStatement, schema: &str) -> bool {
        gap.comments_only()
            && gap
                .replay_step
                .zip(self.comment_schema_start.get(schema))
                .is_some_and(|(step, start)| step < *start)
    }

    pub(super) fn relation_gap_count(&self) -> usize {
        self.opaque_statements.len() - self.routine_only_gaps - self.comment_only_gaps
    }
}

use serde::{Deserialize, Serialize};

/// Source file and 1-based line where a schema object or poisoning statement originated.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SchemaProvenance {
    pub file: String,
    pub line: usize,
    #[serde(skip)]
    pub(crate) replay_step: Option<usize>,
    #[serde(skip)]
    pub(crate) preserves_namespace: bool,
}

impl SchemaProvenance {
    pub fn new(file: impl Into<String>, line: usize) -> Self {
        Self {
            file: file.into(),
            line: line.max(1),
            replay_step: None,
            preserves_namespace: false,
        }
    }
}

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
}

impl SchemaCoverageCategory {
    pub const ALL: [Self; 6] = [
        Self::Columns,
        Self::Constraints,
        Self::Indexes,
        Self::Triggers,
        Self::Partitions,
        Self::Rls,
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
        replay_step: Option<usize>,
    },
}

impl CategoryCoverage {
    pub fn is_proven(&self) -> bool {
        matches!(self, Self::Proven)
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
}

/// Per-category coverage for a single relation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelationCoverage {
    pub columns: CategoryCoverage,
    pub constraints: CategoryCoverage,
    pub indexes: CategoryCoverage,
    pub triggers: CategoryCoverage,
    pub partitions: CategoryCoverage,
    pub rls: CategoryCoverage,
}

impl RelationCoverage {
    pub fn proven() -> Self {
        Self {
            columns: CategoryCoverage::Proven,
            constraints: CategoryCoverage::Proven,
            indexes: CategoryCoverage::Proven,
            triggers: CategoryCoverage::Proven,
            partitions: CategoryCoverage::Proven,
            rls: CategoryCoverage::Proven,
        }
    }

    pub fn category(&self, category: SchemaCoverageCategory) -> &CategoryCoverage {
        match category {
            SchemaCoverageCategory::Columns => &self.columns,
            SchemaCoverageCategory::Constraints => &self.constraints,
            SchemaCoverageCategory::Indexes => &self.indexes,
            SchemaCoverageCategory::Triggers => &self.triggers,
            SchemaCoverageCategory::Partitions => &self.partitions,
            SchemaCoverageCategory::Rls => &self.rls,
        }
    }

    pub fn all_proven(&self) -> bool {
        SchemaCoverageCategory::ALL
            .iter()
            .all(|category| self.category(*category).is_proven())
    }

    pub(crate) fn mark_unknown(
        &mut self,
        category: SchemaCoverageCategory,
        reason: &str,
        provenance: &SchemaProvenance,
    ) {
        let slot = match category {
            SchemaCoverageCategory::Columns => &mut self.columns,
            SchemaCoverageCategory::Constraints => &mut self.constraints,
            SchemaCoverageCategory::Indexes => &mut self.indexes,
            SchemaCoverageCategory::Triggers => &mut self.triggers,
            SchemaCoverageCategory::Partitions => &mut self.partitions,
            SchemaCoverageCategory::Rls => &mut self.rls,
        };
        if slot.is_proven() || slot.allows_only_removal() {
            *slot = CategoryCoverage::Unknown {
                reason: reason.to_string(),
                file: provenance.file.clone(),
                line: provenance.line,
                removal_only: false,
                replay_step: provenance.replay_step,
            };
        }
    }

    pub(crate) fn mark_possible_partition_removal(
        &mut self,
        reason: &str,
        provenance: &SchemaProvenance,
    ) {
        if self.partitions.is_proven() {
            self.partitions = CategoryCoverage::Unknown {
                reason: reason.to_string(),
                file: provenance.file.clone(),
                line: provenance.line,
                removal_only: true,
                replay_step: provenance.replay_step,
            };
        }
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
    #[serde(skip)]
    pub(crate) preserves_namespace: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SchemaRelationKind {
    Table,
    PartitionedTable,
    ForeignTable,
    View,
    MaterializedView,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SchemaGeneratedKind {
    Stored,
    Virtual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SchemaIdentityKind {
    Always,
    ByDefault,
}

impl SchemaIdentityKind {
    pub fn pg_code(self) -> &'static str {
        match self {
            Self::Always => "a",
            Self::ByDefault => "d",
        }
    }
}

use super::{CategoryCoverage, SchemaCoverageCategory, SchemaProvenance};
use serde::{Deserialize, Serialize};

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
        if slot.has_proven_partition_links() || slot.allows_only_removal() {
            *slot = CategoryCoverage::Unknown {
                reason: reason.to_string(),
                file: provenance.file.clone(),
                line: provenance.line,
                removal_only: false,
                children_only: false,
                replay_step: provenance.replay_step,
            };
        }
    }

    pub(crate) fn mark_possible_new_partition(
        &mut self,
        reason: &str,
        provenance: &SchemaProvenance,
    ) {
        if self.partitions.is_proven() {
            self.partitions = CategoryCoverage::Unknown {
                reason: reason.to_string(),
                file: provenance.file.clone(),
                line: provenance.line,
                removal_only: false,
                children_only: true,
                replay_step: provenance.replay_step,
            };
        }
    }

    pub(crate) fn mark_possible_partition_removal(
        &mut self,
        reason: &str,
        provenance: &SchemaProvenance,
    ) {
        if self.partitions.has_proven_partition_links() {
            self.partitions = CategoryCoverage::Unknown {
                reason: reason.to_string(),
                file: provenance.file.clone(),
                line: provenance.line,
                removal_only: true,
                children_only: false,
                replay_step: provenance.replay_step,
            };
        }
    }
}

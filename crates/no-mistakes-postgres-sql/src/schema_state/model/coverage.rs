mod partitions;

use super::{CategoryCoverage, SchemaCoverageCategory, SchemaProvenance};
use serde::{Deserialize, Serialize};

/// Per-category coverage for a single relation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelationCoverage {
    #[serde(
        default = "proven_comments",
        skip_serializing_if = "CategoryCoverage::is_proven"
    )]
    pub table_comments: CategoryCoverage,
    #[serde(
        default = "proven_comments",
        skip_serializing_if = "CategoryCoverage::is_proven"
    )]
    pub column_comments: CategoryCoverage,
    pub columns: CategoryCoverage,
    pub constraints: CategoryCoverage,
    pub indexes: CategoryCoverage,
    pub triggers: CategoryCoverage,
    pub partitions: CategoryCoverage,
    pub rls: CategoryCoverage,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    primary_key_preserved: bool,
    #[serde(skip)]
    index_removals_only: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    non_primary_constraints_preserved: bool,
}

fn proven_comments() -> CategoryCoverage {
    CategoryCoverage::Proven
}

impl RelationCoverage {
    pub fn proven() -> Self {
        Self {
            columns: CategoryCoverage::Proven,
            table_comments: CategoryCoverage::Proven,
            column_comments: CategoryCoverage::Proven,
            constraints: CategoryCoverage::Proven,
            indexes: CategoryCoverage::Proven,
            triggers: CategoryCoverage::Proven,
            partitions: CategoryCoverage::Proven,
            rls: CategoryCoverage::Proven,
            primary_key_preserved: false,
            index_removals_only: false,
            non_primary_constraints_preserved: false,
        }
    }

    pub fn category(&self, category: SchemaCoverageCategory) -> &CategoryCoverage {
        match category {
            SchemaCoverageCategory::Columns => &self.columns,
            SchemaCoverageCategory::TableComments => &self.table_comments,
            SchemaCoverageCategory::ColumnComments => &self.column_comments,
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

    #[doc(hidden)]
    pub fn primary_key_proven(&self) -> bool {
        self.constraints.is_proven() || self.primary_key_preserved
    }

    /// Uncertainty about index bindings comes from drops of known indexes.
    pub fn index_removals_only(&self) -> bool {
        self.index_removals_only
    }

    pub(crate) fn mark_possible_index_removal(&mut self, reason: &str, at: &SchemaProvenance) {
        if self.indexes.is_proven() {
            self.mark_mutation_unknown(SchemaCoverageCategory::Indexes, reason, at);
            self.index_removals_only = true;
        }
    }

    pub fn non_primary_constraints_proven(&self) -> bool {
        self.constraints.is_proven() || self.non_primary_constraints_preserved
    }

    pub(crate) fn mark_primary_key_unknown(&mut self, reason: &str, provenance: &SchemaProvenance) {
        let preserved = self.non_primary_constraints_proven();
        self.mark_unknown(SchemaCoverageCategory::Constraints, reason, provenance);
        self.non_primary_constraints_preserved = preserved;
    }

    pub(crate) fn mark_non_primary_constraint_unknown(
        &mut self,
        reason: &str,
        provenance: &SchemaProvenance,
    ) {
        let primary_key_preserved = self.primary_key_proven();
        self.mark_unknown(SchemaCoverageCategory::Constraints, reason, provenance);
        self.primary_key_preserved = primary_key_preserved;
    }

    pub(crate) fn mark_unknown(
        &mut self,
        category: SchemaCoverageCategory,
        reason: &str,
        provenance: &SchemaProvenance,
    ) {
        self.mark_unknown_as(category, reason, provenance, false);
    }

    pub(crate) fn mark_mutation_unknown(
        &mut self,
        category: SchemaCoverageCategory,
        reason: &str,
        provenance: &SchemaProvenance,
    ) {
        self.mark_unknown_as(category, reason, provenance, true);
    }

    fn mark_unknown_as(
        &mut self,
        category: SchemaCoverageCategory,
        reason: &str,
        provenance: &SchemaProvenance,
        mutation: bool,
    ) {
        if category == SchemaCoverageCategory::Constraints {
            self.primary_key_preserved = false;
            self.non_primary_constraints_preserved = false;
        }
        if category == SchemaCoverageCategory::Indexes {
            self.index_removals_only = false;
        }
        let slot = self.slot_mut(category);
        // A mutation invalidates pre-mutation evidence. Keep the first gap's provenance
        // for migration-path filtering. The opaque statement records its own location.
        if mutation {
            if let CategoryCoverage::Unknown {
                mutation: slot_mutation,
                ..
            } = slot
            {
                *slot_mutation = true;
                return;
            }
        }
        if slot.has_proven_partition_links() || slot.allows_only_removal() {
            *slot = unknown_coverage(reason, provenance, mutation);
        }
    }

    pub(crate) fn force_unknown(
        &mut self,
        category: SchemaCoverageCategory,
        reason: &str,
        provenance: &SchemaProvenance,
    ) {
        *self.slot_mut(category) = unknown_coverage(reason, provenance, false);
    }

    fn slot_mut(&mut self, category: SchemaCoverageCategory) -> &mut CategoryCoverage {
        match category {
            SchemaCoverageCategory::Columns => &mut self.columns,
            SchemaCoverageCategory::TableComments => &mut self.table_comments,
            SchemaCoverageCategory::ColumnComments => &mut self.column_comments,
            SchemaCoverageCategory::Constraints => &mut self.constraints,
            SchemaCoverageCategory::Indexes => &mut self.indexes,
            SchemaCoverageCategory::Triggers => &mut self.triggers,
            SchemaCoverageCategory::Partitions => &mut self.partitions,
            SchemaCoverageCategory::Rls => &mut self.rls,
        }
    }
}

fn unknown_coverage(
    reason: &str,
    provenance: &SchemaProvenance,
    mutation: bool,
) -> CategoryCoverage {
    CategoryCoverage::Unknown {
        reason: reason.to_string(),
        file: provenance.file.clone(),
        line: provenance.line,
        removal_only: false,
        children_only: false,
        replay_step: provenance.replay_step,
        mutation,
    }
}

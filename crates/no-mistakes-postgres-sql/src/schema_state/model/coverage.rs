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
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    primary_key_preserved: bool,
    #[serde(skip)]
    index_removals_only: bool,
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
            primary_key_preserved: false,
            index_removals_only: false,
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
            self.mark_unknown(SchemaCoverageCategory::Indexes, reason, at);
            self.index_removals_only = true;
        }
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
        }
        if category == SchemaCoverageCategory::Indexes {
            self.index_removals_only = false;
        }
        let slot = self.slot_mut(category);
        // A mutation invalidation must not leave additive uncertainty in
        // place: snapshot evidence matching the pre-mutation rows is no
        // longer final once a conditional change may have rewritten them.
        // The escalation flips only the mutation bit: the additive gap keeps
        // its own provenance because the strict finding must stay at the
        // evidence gap's location (an include filter scopes findings by
        // migration path), and the opaque mutation already records its own
        // location as a separate opaque statement.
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
                mutation: false,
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
                mutation: false,
            };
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

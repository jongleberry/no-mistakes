use super::{CategoryCoverage, RelationCoverage, SchemaProvenance};

impl RelationCoverage {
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
}

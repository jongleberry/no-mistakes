use super::{SchemaCoverageCategory, SchemaProvenance, SchemaRelation};

pub(crate) type RelationKey = (String, String);

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PartitionRename {
    peer: RelationKey,
    attached: bool,
}

impl SchemaRelation {
    pub(crate) fn mark_unknown(
        &mut self,
        category: SchemaCoverageCategory,
        reason: &str,
        provenance: &SchemaProvenance,
    ) {
        if category == SchemaCoverageCategory::Partitions {
            self.invalidate_rename_attachment();
        }
        if category == SchemaCoverageCategory::Indexes {
            for index in self.indexes.values_mut() {
                index.invalidate(provenance);
            }
        }
        self.coverage.mark_unknown(category, reason, provenance);
    }

    pub(crate) fn mark_mutation_unknown(
        &mut self,
        category: SchemaCoverageCategory,
        reason: &str,
        provenance: &SchemaProvenance,
    ) {
        if category == SchemaCoverageCategory::Partitions {
            self.invalidate_rename_attachment();
        }
        if category == SchemaCoverageCategory::Indexes {
            for index in self.indexes.values_mut() {
                index.invalidate(provenance);
            }
        }
        self.coverage
            .mark_mutation_unknown(category, reason, provenance);
    }
}

impl SchemaRelation {
    pub(crate) fn record_partition_rename(&mut self, peer: RelationKey) {
        self.partition_rename = Some(PartitionRename {
            peer,
            attached: true,
        });
    }

    pub(crate) fn rename_peer(&self) -> Option<&RelationKey> {
        self.partition_rename.as_ref().map(|rename| &rename.peer)
    }

    pub fn rename_attachment_peer(&self) -> Option<&(String, String)> {
        self.partition_rename
            .as_ref()
            .filter(|rename| rename.attached)
            .map(|rename| &rename.peer)
    }

    pub(crate) fn mark_possible_detachment(&mut self, reason: &str, provenance: &SchemaProvenance) {
        self.invalidate_rename_attachment();
        self.coverage
            .mark_possible_partition_removal(reason, provenance);
    }

    fn invalidate_rename_attachment(&mut self) {
        if let Some(rename) = self.partition_rename.as_mut() {
            rename.attached = false;
        }
    }
}

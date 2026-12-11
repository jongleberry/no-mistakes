use super::{SchemaProvenance, SchemaRelation, SchemaRelationKind};
use crate::schema_state::SqlQualifiedName;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartitionParent<'a> {
    Replayed { schema: &'a str, name: &'a str },
    Authored(&'a SqlQualifiedName),
}

type RelationKey = (String, String);

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PossibleTableReplacement {
    pub(crate) partition_of: Option<RelationKey>,
    pub(crate) unresolved_partition_parent: Option<SqlQualifiedName>,
    pub(crate) kind: SchemaRelationKind,
    pub(crate) inherited_from: Vec<RelationKey>,
    pub(crate) foreign_server: Option<String>,
}

impl PossibleTableReplacement {
    fn parents(&self) -> impl Iterator<Item = &RelationKey> {
        self.partition_of.iter().chain(&self.inherited_from)
    }
}

impl SchemaRelation {
    pub fn may_be_absent(&self) -> bool {
        self.possibly_absent
    }

    /// Catalogs can omit ordinary partition leaves and count them under their parent.
    pub fn possible_partition_leaf_parents(&self) -> impl Iterator<Item = PartitionParent<'_>> {
        leaf_parent(
            self.kind,
            self.partition_of.as_ref(),
            self.unresolved_partition_parent.as_ref(),
        )
        .into_iter()
        .chain(self.possible_replacements.iter().filter_map(|replacement| {
            leaf_parent(
                replacement.kind,
                replacement.partition_of.as_ref(),
                replacement.unresolved_partition_parent.as_ref(),
            )
        }))
    }

    pub fn has_foreign_table_candidate(&self) -> bool {
        self.kind == SchemaRelationKind::ForeignTable
            || self
                .possible_replacements
                .iter()
                .any(|replacement| replacement.kind == SchemaRelationKind::ForeignTable)
    }

    pub(crate) fn possible_inheritance_parents(&self) -> impl Iterator<Item = &RelationKey> {
        self.possible_replacements
            .iter()
            .flat_map(|replacement| &replacement.inherited_from)
            .chain(
                self.inherited_from
                    .iter()
                    .chain(&self.partition_of)
                    .filter(|_| !self.coverage.partitions.has_proven_partition_links()),
            )
    }

    pub(crate) fn mark_possible_removal(&mut self, reason: &str, provenance: &SchemaProvenance) {
        self.possibly_absent = true;
        self.mark_possible_detachment(reason, provenance);
    }

    pub(crate) fn refresh_replacement_parents(&mut self) {
        self.possible_replacement_parents = self
            .possible_replacements
            .iter()
            .flat_map(PossibleTableReplacement::parents)
            .cloned()
            .collect();
    }

    pub(crate) fn rename_replacement_parent(&mut self, old: &RelationKey, new: &RelationKey) {
        for replacement in &mut self.possible_replacements {
            for parent in replacement
                .partition_of
                .iter_mut()
                .chain(&mut replacement.inherited_from)
            {
                if parent == old {
                    parent.clone_from(new);
                }
            }
        }
        if self.possible_replacement_parents.remove(old) {
            self.possible_replacement_parents.insert(new.clone());
        }
    }
}

fn leaf_parent<'a>(
    kind: SchemaRelationKind,
    replayed: Option<&'a RelationKey>,
    authored: Option<&'a SqlQualifiedName>,
) -> Option<PartitionParent<'a>> {
    if kind != SchemaRelationKind::Table {
        return None;
    }
    replayed
        .map(|(schema, name)| PartitionParent::Replayed { schema, name })
        .or_else(|| authored.map(PartitionParent::Authored))
}

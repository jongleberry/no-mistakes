use super::{SchemaProvenance, SchemaRelation};

type RelationKey = (String, String);

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PossibleTableReplacement {
    pub(crate) partition_of: Option<RelationKey>,
    pub(crate) partition_parent_unresolved: bool,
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

    pub fn has_unresolved_partition_parent(&self) -> bool {
        self.partition_parent_unresolved
            || self
                .possible_replacements
                .iter()
                .any(|replacement| replacement.partition_parent_unresolved)
    }

    pub(crate) fn mark_possible_removal(&mut self, reason: &str, provenance: &SchemaProvenance) {
        self.possibly_absent = true;
        self.coverage
            .mark_possible_partition_removal(reason, provenance);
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

use super::{SchemaProvenance, SchemaRelation, SchemaRelationKind};
use crate::schema_state::SchemaState;
use crate::schema_state::SqlQualifiedName;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartitionParent<'a> {
    Replayed { schema: &'a str, name: &'a str },
    Authored(&'a SqlQualifiedName),
}

type RelationKey = (String, String);

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct InheritanceParentCandidates {
    pub(crate) keys: Vec<RelationKey>,
    /// An untracked binding or a detached alternative can survive all modeled parent drops.
    pub(crate) may_survive_without_known_parent: bool,
}

impl InheritanceParentCandidates {
    pub(crate) fn required(parent: RelationKey) -> Self {
        Self {
            keys: vec![parent],
            may_survive_without_known_parent: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PossibleTableReplacement {
    pub(crate) partition_of: Option<RelationKey>,
    pub(crate) unresolved_partition_parent: Option<SqlQualifiedName>,
    pub(crate) kind: SchemaRelationKind,
    /// Each group contains the feasible bindings of one authored inheritance parent.
    pub(crate) inheritance_parent_candidates: Vec<InheritanceParentCandidates>,
    pub(crate) foreign_server: Option<String>,
}

impl PossibleTableReplacement {
    fn parents(&self) -> impl Iterator<Item = &RelationKey> {
        self.partition_of.iter().chain(self.inheritance_parents())
    }

    fn inheritance_parents(&self) -> impl Iterator<Item = &RelationKey> {
        self.inheritance_parent_candidates
            .iter()
            .flat_map(|group| &group.keys)
    }

    pub(crate) fn retain_after_parent_drop(
        &mut self,
        dropped: &BTreeSet<RelationKey>,
        cascade: bool,
        changed: &mut bool,
    ) -> bool {
        if self
            .partition_of
            .as_ref()
            .is_some_and(|parent| dropped.contains(parent))
        {
            *changed = true;
            return false;
        }
        !cascade
            || self
                .inheritance_parent_candidates
                .iter_mut()
                .all(|parents| {
                    let before = parents.keys.len();
                    parents.keys.retain(|parent| !dropped.contains(parent));
                    *changed |= parents.keys.len() != before;
                    parents.may_survive_without_known_parent || !parents.keys.is_empty()
                })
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
            .flat_map(PossibleTableReplacement::inheritance_parents)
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

    pub(crate) fn allow_detached_replacement(&mut self, parents: &[RelationKey]) {
        for replacement in &mut self.possible_replacements {
            for group in &mut replacement.inheritance_parent_candidates {
                if parents.iter().any(|parent| group.keys.contains(parent)) {
                    group.may_survive_without_known_parent = true;
                }
            }
        }
    }

    pub(crate) fn rename_replacement_parent(&mut self, old: &RelationKey, new: &RelationKey) {
        for replacement in &mut self.possible_replacements {
            for parent in replacement.partition_of.iter_mut().chain(
                replacement
                    .inheritance_parent_candidates
                    .iter_mut()
                    .flat_map(|group| &mut group.keys),
            ) {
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

impl SchemaState {
    pub(crate) fn retain_possible_inheritance_parent_rename(
        &mut self,
        old: &RelationKey,
        new: &RelationKey,
    ) {
        for relation in self.relations.values_mut() {
            if !relation.possible_replacement_parents.contains(old) {
                continue;
            }
            for replacement in &mut relation.possible_replacements {
                for group in &mut replacement.inheritance_parent_candidates {
                    if group.keys.contains(old) && !group.keys.contains(new) {
                        group.keys.push(new.clone());
                        relation.possible_replacement_parents.insert(new.clone());
                    }
                }
            }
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

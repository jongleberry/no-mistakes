//! Statements that change some index without taking it away, such as
//! `EXECUTE format('ALTER INDEX %s RENAME TO %I', ...)`. The replay leaves them out, so that every
//! key stays judged. What they leave in doubt is which index a later drop removes.
use super::names_table;
use no_mistakes_postgres_sql::sql_names::may_name;
use no_mistakes_postgres_sql::{
    SchemaIndex, SchemaProvenance, SchemaRelation, SchemaState, SqlSchemaEventKind as Kind,
    SqlSchemaFileFacts,
};
use std::collections::{BTreeMap, BTreeSet};

mod drops;
mod left_out;
pub(super) use left_out::UnknownMoves;

/// The order of a file in the replay, and a line.
type Place = (usize, usize);

/// An index called `index` may go when one called `with` is dropped.
struct Move {
    at: Place,
    index: String,
    with: String,
    /// `with` is the parent that `index` was attached to, not its new name.
    attached: bool,
    /// It runs for certain. The replay follows it when the migrations make the index.
    certain: bool,
}

/// A drop that may remove the index of `moves[from]`.
struct Drop {
    from: usize,
    file: String,
    line: usize,
    /// The table of an `ALTER TABLE ... DROP CONSTRAINT`.
    table: Option<String>,
}

#[derive(Default)]
pub(super) struct MovedIndexes {
    order: BTreeMap<String, usize>,
    moves: Vec<Move>,
    drops: Vec<Drop>,
    /// `DROP INDEX IF EXISTS` does nothing for an index that has another name by then.
    skippable: BTreeSet<Place>,
    /// Statements in a block that also runs a text that nobody can read.
    unread: BTreeSet<Place>,
}

impl MovedIndexes {
    /// Reads the moves from the facts that still have them, and the drops that follow.
    pub(super) fn find(files: &[(&str, &SqlSchemaFileFacts)], state: &SchemaState) -> Self {
        let mut found = Self {
            order: state.migration_order.iter().cloned().zip(0..).collect(),
            ..Self::default()
        };
        for (file, facts) in files {
            for event in &facts.schema_events {
                let at = found.place(file, event.line);
                if event.beside_unread {
                    found.unread.insert(at);
                }
                let (index, with, attached, conditional) = match &event.kind {
                    Kind::RenameIndex(it) => (&it.name.name, &it.new, false, it.conditional),
                    Kind::AttachIndex(it) => {
                        (&it.partition.name, &it.parent.name, true, it.conditional)
                    }
                    _ => continue,
                };
                found.moves.push(Move {
                    at,
                    certain: !conditional,
                    index: index.clone(),
                    with: with.clone(),
                    attached,
                });
            }
        }
        if !found.moves.is_empty() {
            found.follow_drops(files, state);
        }
        found
    }

    /// Whether `DROP INDEX IF EXISTS` at `at` may have done nothing, because the index had
    /// another name by then.
    pub(super) fn may_have_spared(&self, index: &SchemaIndex, at: &SchemaProvenance) -> bool {
        let at = self.place_of(at);
        let renamed = |it: &Move| !it.attached && it.at < at && self.moved(it, index);
        self.skippable.contains(&at) && self.moves.iter().any(renamed)
    }

    /// A later rename of an index that no migration creates to the name of the index that was
    /// dropped at `at`.
    pub(super) fn may_have_replaced(
        &self,
        index: &SchemaIndex,
        at: &SchemaProvenance,
    ) -> Option<(&str, usize)> {
        let at = self.place_of(at);
        let mut moves = self.moves.iter();
        let (order, line) = moves
            .find(|it| !it.attached && at < it.at && it.with == index.name)?
            .at;
        let (file, _) = self.order.iter().find(|(_, place)| **place == order)?;
        Some((file, line))
    }

    pub(super) fn beside_unread(&self, (file, line): (&str, usize)) -> bool {
        self.unread.contains(&self.place(file, line))
    }

    /// A drop of an unknown name, parent index, or table constraint that may have removed `index`.
    pub(super) fn may_have_dropped(
        &self,
        relation: &SchemaRelation,
        index: &SchemaIndex,
    ) -> Option<(&str, usize)> {
        let partition =
            relation.partition_of.is_some() || !relation.coverage.partitions.is_proven();
        let drops = |drop: &&Drop| {
            let from = &self.moves[drop.from];
            let here = drop.table.as_ref().is_none_or(|table| {
                index.constraint_backed && names_table(table, &relation.schema, &relation.name)
            });
            here && self.moved(from, index) && (partition || !from.attached)
        };
        let drop = self.drops.iter().find(drops)?;
        Some((&drop.file, drop.line))
    }

    /// Whether a statement ran before the index was made, so that it left the index alone.
    pub(super) fn precedes(&self, (file, line): (&str, usize), index: &SchemaIndex) -> bool {
        self.place(file, line) < self.place_of(&index.provenance)
    }

    fn moved(&self, from: &Move, index: &SchemaIndex) -> bool {
        self.place_of(&index.provenance) < from.at && may_name(&from.index, &index.name)
    }

    fn place_of(&self, at: &SchemaProvenance) -> Place {
        self.place(&at.file, at.line)
    }

    fn place(&self, file: &str, line: usize) -> Place {
        let order = self.order.get(file).copied().unwrap_or_default();
        (order, line.max(1))
    }
}

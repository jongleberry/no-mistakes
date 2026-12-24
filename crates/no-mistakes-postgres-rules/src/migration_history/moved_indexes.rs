//! Statements that change some index without taking it away, such as
//! `EXECUTE format('ALTER INDEX %s RENAME TO %I', ...)`. The replay leaves them out, so that every
//! key stays judged. What they leave in doubt is which index a later drop removes.
use super::names_table;
use no_mistakes_postgres_sql::schema_state::OpaqueTablePresence;
use no_mistakes_postgres_sql::sql_names::may_name;
use no_mistakes_postgres_sql::{
    SchemaCoverageCategory as Category, SchemaIndex, SchemaProvenance, SchemaRelation, SchemaState,
    SqlSchemaEventKind as Kind, SqlSchemaFileFacts, SqlUnanalyzableStatement,
};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

mod drops;

/// The order of a file in the replay, and a line.
type Place = (usize, usize);

/// An index called `index` may go when one called `with` is dropped.
struct Move {
    at: Place,
    index: String,
    with: String,
    /// `with` is the parent that `index` was attached to, not its new name.
    attached: bool,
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
}

impl MovedIndexes {
    /// The facts of a file without the statements that keep every index.
    pub(super) fn leave_out(facts: &SqlSchemaFileFacts) -> Cow<'_, SqlSchemaFileFacts> {
        let events = &facts.schema_events;
        let unread = &facts.unanalyzable_statements;
        if !events.iter().any(|it| keeps_index(&it.kind)) && !unread.iter().any(sets_option) {
            return Cow::Borrowed(facts);
        }
        let mut facts = facts.clone();
        facts.schema_events.retain(|it| !keeps_index(&it.kind));
        facts.unanalyzable_statements.retain(|it| !sets_option(it));
        Cow::Owned(facts)
    }

    /// Reads the moves from the facts that still have them, and the drops that follow.
    pub(super) fn find(files: &[(&str, &SqlSchemaFileFacts)], state: &SchemaState) -> Self {
        let mut found = Self {
            order: state.migration_order.iter().cloned().zip(0..).collect(),
            ..Self::default()
        };
        for (file, facts) in files {
            for event in &facts.schema_events {
                let (index, with, attached) = match &event.kind {
                    Kind::RenameIndex(it) if it.conditional => (&it.name.name, &it.new, false),
                    Kind::AttachIndex(it) if it.conditional => {
                        (&it.partition.name, &it.parent.name, true)
                    }
                    _ => continue,
                };
                found.moves.push(Move {
                    at: found.place(file, event.line),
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

    /// A drop of an unknown name, or of a parent index, that may have removed `index`.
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

fn keeps_index(event: &Kind) -> bool {
    match event {
        Kind::RenameIndex(rename) => rename.conditional,
        Kind::AttachIndex(attach) => attach.conditional,
        // A `COMMENT ON INDEX` that may run is the one event with this shape.
        Kind::Opaque {
            target: None,
            categories,
            table_presence: OpaqueTablePresence::None,
            ..
        } => categories == &[Category::Indexes],
        _ => false,
    }
}

/// `ALTER INDEX` with an option that the parser does not read, such as `SET (fillfactor = 70)`.
fn sets_option(statement: &SqlUnanalyzableStatement) -> bool {
    let head = statement.head.to_ascii_uppercase();
    let mut words = head.split_whitespace();
    statement.valid_unsupported
        && words.next() == Some("ALTER")
        && words.next() == Some("INDEX")
        && words.any(|word| matches!(word, "SET" | "RESET"))
}

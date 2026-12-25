//! The drops that may remove an index under the name that an earlier statement gave it.
use super::{Drop, Move, MovedIndexes, Place};
use no_mistakes_postgres_sql::sql_names::{is_dynamic, may_name};
use no_mistakes_postgres_sql::{
    SchemaRelation, SchemaRelationKind, SchemaState, SqlSchemaEvent, SqlSchemaEventKind as Kind,
    SqlSchemaFileFacts, SqlSchemaTableMutation as Mutation,
};
use std::collections::BTreeMap;

/// Where the migrations create (`true`) and drop each index name that they write.
type Uses<'a> = BTreeMap<&'a str, Vec<(Place, bool)>>;

impl MovedIndexes {
    pub(super) fn follow_drops(
        &mut self,
        files: &[(&str, &SqlSchemaFileFacts)],
        state: &SchemaState,
    ) {
        let uses = self.uses(files);
        // The replay already followed the certain moves of an index that the migrations make.
        self.moves.retain(|it| {
            let name = if it.attached { &it.with } else { &it.index };
            !it.certain || !last_created(&uses, name, it.at)
        });
        self.moves.sort_by_key(|it| it.at);
        for (file, facts) in files {
            for event in &facts.schema_events {
                let Some((name, table)) = dropped(event) else {
                    continue;
                };
                let at = self.place(file, event.line);
                if let Kind::DropIndex {
                    if_exists: true, ..
                } = event.kind
                {
                    self.skippable.insert(at);
                }
                let owner = self.owner(state, at, name);
                let known = owner.is_some()
                    || last_created(&uses, name, at)
                    || table.is_some() && self.drops_check_or_key(state, at, name);
                let partitioned =
                    owner.is_some_and(|it| it.kind == SchemaRelationKind::PartitionedTable);
                // The migrations make an index of this name, and a rename may have given it
                // to another one since.
                let given = |it: &Move| it.with == name && !created_between(&uses, name, it.at, at);
                let may_mean = |it: &Move| {
                    (!known || it.attached && partitioned || given(it)) && reaches(it, name)
                };
                // Back through the names that the dropped index may have had before.
                let mut earlier: Vec<&str> = Vec::new();
                for (from, it) in self.moves.iter().enumerate().rev() {
                    let before = || earlier.iter().any(|name| reaches(it, name));
                    if it.at < at && (may_mean(it) || before()) {
                        earlier.push(&it.index);
                        self.drops.push(Drop {
                            from,
                            file: (*file).to_owned(),
                            line: event.line.max(1),
                            table: table.map(str::to_owned),
                        });
                    }
                }
            }
        }
    }

    fn uses<'a>(&self, files: &[(&str, &'a SqlSchemaFileFacts)]) -> Uses<'a> {
        let mut uses = Uses::new();
        for (file, facts) in files {
            for event in &facts.schema_events {
                let at = self.place(file, event.line);
                let mut record = |name: &'a str, created| {
                    uses.entry(name).or_default().push((at, created));
                };
                match &event.kind {
                    Kind::CreateIndex(index) => {
                        index.name.iter().for_each(|name| record(&name.name, true));
                    }
                    Kind::DropIndex { name, .. } => record(&name.name, false),
                    Kind::RenameIndex(it) if !it.conditional => {
                        record(&it.name.name, false);
                        record(&it.new, true);
                    }
                    _ => {}
                }
            }
        }
        uses
    }

    /// The table whose index a drop at `at` removed, or may have removed.
    fn owner<'a>(
        &self,
        state: &'a SchemaState,
        at: Place,
        name: &str,
    ) -> Option<&'a SchemaRelation> {
        state.relations.values().find(|relation| {
            let live = relation.indexes.get(name);
            let mut removed = relation.removed_indexes.iter();
            live.is_some_and(|index| self.place_of(&index.provenance) < at)
                || removed.any(|(index, by)| self.place_of(by) == at && index.name == name)
        })
    }

    fn drops_check_or_key(&self, state: &SchemaState, at: Place, name: &str) -> bool {
        let mut removed = state.removed_constraints.iter();
        removed.any(|gone| self.place_of(&gone.removed) == at && gone.name == name)
    }
}

/// The index or constraint that a statement drops, with the table when it names one.
fn dropped(event: &SqlSchemaEvent) -> Option<(&str, Option<&str>)> {
    match &event.kind {
        Kind::DropIndex { name, .. } | Kind::ConditionalDropIndex { name, .. } => {
            Some((&name.name, None))
        }
        Kind::AlterTable {
            table,
            mutation: Mutation::DropConstraint { name, .. },
            ..
        } => Some((name, Some(&table.name))),
        _ => None,
    }
}

/// Whether the index that a drop calls `name` may be the one that `it` moved.
fn reaches(it: &Move, name: &str) -> bool {
    is_dynamic(name) || may_name(&it.with, name)
}

fn created_between(uses: &Uses<'_>, name: &str, from: Place, to: Place) -> bool {
    uses.get(name).is_some_and(|uses| {
        let mut uses = uses.iter();
        uses.any(|(place, created)| *created && from < *place && *place < to)
    })
}

/// Whether the last statement about `name` before `at` creates it. Its table may be gone since.
fn last_created(uses: &Uses<'_>, name: &str, at: Place) -> bool {
    uses.get(name).is_some_and(|uses| {
        let before = uses.iter().filter(|(place, _)| *place < at);
        before
            .max_by_key(|(place, _)| *place)
            .is_some_and(|(_, created)| *created)
    })
}

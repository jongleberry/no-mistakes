//! What the replay recorded for the constraints that one statement declares.
use super::{names_table, same_name, MigrationHistory};
use no_mistakes_postgres_sql::{
    RemovedConstraint, SchemaProvenance, SchemaRelation, SqlSchemaConstraintDef, SqlSchemaFileFacts,
};
use std::collections::BTreeSet;

/// A foreign key or check that the replay applied.
#[derive(Clone, Copy)]
pub(crate) struct Recorded<'a> {
    pub(crate) table: (&'a str, &'a str),
    pub(crate) name: &'a str,
    /// The columns of a foreign key; empty for a check.
    pub(crate) columns: &'a [String],
    pub(crate) validated: bool,
    pub(crate) declared: &'a SchemaProvenance,
    end: End<'a>,
}

#[derive(Clone, Copy)]
enum End<'a> {
    Live(&'a SchemaRelation),
    Removed(&'a SchemaProvenance),
}

pub(crate) enum Fate<'a> {
    Live(&'a SchemaRelation, Recorded<'a>),
    /// A later migration removed it, with a statement on its own table.
    Removed,
    /// Anything else, such as a declaration that the replay never applied. A rule must then
    /// answer from the statements alone.
    Unknown,
}

/// The place of one statement in a file.
pub(crate) struct Statement {
    file: String,
    /// A constraint often starts on a later line than its `ALTER TABLE` or `CREATE TABLE`.
    lines: BTreeSet<usize>,
    /// How many foreign keys and checks it declares.
    declares: usize,
    /// Whether `declares` leaves out the checks.
    keys_only: bool,
}

impl Statement {
    pub(crate) fn at(file: &str, facts: &SqlSchemaFileFacts, line: usize) -> Self {
        let events = || {
            facts
                .schema_events
                .iter()
                .filter(|event| event.line == line)
        };
        let counted = |constraint: &&SqlSchemaConstraintDef| {
            matches!(
                constraint,
                SqlSchemaConstraintDef::ForeignKey { .. } | SqlSchemaConstraintDef::Check { .. }
            )
        };
        Self {
            file: file.to_owned(),
            lines: events()
                .flat_map(|event| event.constraint_lines())
                .chain([line.max(1)])
                .collect(),
            declares: events()
                .flat_map(|event| event.constraints())
                .filter(counted)
                .count(),
            keys_only: false,
        }
    }

    /// The foreign keys of one line, without the checks beside them.
    pub(crate) fn of_keys(file: &str, line: usize, declares: usize) -> Self {
        Self {
            file: file.to_owned(),
            lines: BTreeSet::from([line]),
            declares,
            keys_only: true,
        }
    }

    pub(crate) fn declares(&self, record: &Recorded<'_>) -> bool {
        let at = record.declared;
        let is_check = record.columns.is_empty();
        at.file == self.file && self.lines.contains(&at.line) && !(self.keys_only && is_check)
    }
}

impl<'a> Recorded<'a> {
    fn live(relation: &'a SchemaRelation) -> impl Iterator<Item = Self> {
        let of = move |name, columns, validated, declared| Self {
            table: (relation.schema.as_str(), relation.name.as_str()),
            name,
            columns,
            validated,
            declared,
            end: End::Live(relation),
        };
        let keys = relation.foreign_keys.values();
        let checks = relation.check_constraints.values();
        keys.filter(|key| key.partition_of.is_none())
            .map(move |key| of(&key.name, &key.columns, key.validated, &key.provenance))
            .chain(
                checks
                    .filter(|check| check.local)
                    .map(move |check| of(&check.name, &[], check.validated, &check.provenance)),
            )
    }

    fn removed(gone: &'a RemovedConstraint) -> Self {
        Self {
            table: (&gone.table.0, &gone.table.1),
            name: &gone.name,
            columns: &gone.columns,
            validated: gone.validated,
            declared: &gone.declared,
            end: End::Removed(&gone.removed),
        }
    }
}

impl MigrationHistory {
    /// Every foreign key and check that the replay applied, live or removed.
    pub(crate) fn recorded(&self) -> impl Iterator<Item = Recorded<'_>> {
        let live = self.relations().flat_map(Recorded::live);
        live.chain(self.state.removed_constraints.iter().map(Recorded::removed))
    }

    /// What became of one declaration of `statement`. `is` finds it by its written name, and
    /// `written` tells whether a record has the written name of any declaration there.
    pub(crate) fn fate(
        &self,
        statement: &Statement,
        is: impl Fn(&Recorded<'_>) -> bool,
        written: impl Fn(&Recorded<'_>) -> bool,
    ) -> Fate<'_> {
        let found: Vec<_> = self
            .recorded()
            .filter(|record| statement.declares(record))
            .collect();
        // A rename leaves one record without its written name. That is certain only when every
        // declaration of the statement has a record.
        let renamed = || match found.iter().filter(|it| !written(it)).collect::<Vec<_>>()[..] {
            [only] if found.len() == statement.declares => Some(only),
            _ => None,
        };
        match found.iter().find(|record| is(record)).or_else(renamed) {
            Some(record) => match record.end {
                End::Live(relation) => Fate::Live(relation, *record),
                End::Removed(at) if self.may_roll_back(record, at) => Fate::Unknown,
                End::Removed(_) => Fate::Removed,
            },
            None => Fate::Unknown,
        }
    }

    fn may_roll_back(&self, record: &Recorded<'_>, at: &SchemaProvenance) -> bool {
        self.is_rollback(record.declared, at, record.table, record.name)
    }

    /// Whether a migration dropped a validated constraint of the table and name that `added` is
    /// written with, so that no earlier validate counts for it. A later rename changes the
    /// names of `added`, not the written ones.
    pub(crate) fn lost_validation(
        &self,
        added: &Recorded<'_>,
        (table, name): (&str, &str),
    ) -> bool {
        self.state.removed_constraints.iter().any(|gone| {
            let record = Recorded::removed(gone);
            // `revert/x.sql` can put back what `deploy/x.sql` drops.
            let put_back = gone.removed.file != added.declared.file
                && super::same_migration(&gone.removed.file, &added.declared.file);
            names_table(table, record.table.0, record.table.1)
                && same_name(name, record.name)
                && record.validated
                && !put_back
                && !self.may_roll_back(&record, &gone.removed)
        })
    }
}

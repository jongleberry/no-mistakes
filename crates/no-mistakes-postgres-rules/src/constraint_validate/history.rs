//! Which `NOT VALID` constraints are left once every selected migration has run.
use crate::migration_history::{
    declared_at, declared_lines, names_table, same_name, Fate, MigrationHistory,
};
use no_mistakes_postgres_sql::{SchemaRelation, SqlNamedConstraint, SqlSchemaFileFacts};
use no_mistakes_rule_kernel::paths::relative_slash_path;
use std::collections::BTreeSet;
use std::path::Path;

pub(super) struct Declared<'a> {
    /// The file's place in migration order, then the line.
    pub(super) order: (usize, usize),
    pub(super) file: String,
    /// Where schema replay can have recorded it.
    lines: BTreeSet<usize>,
    pub(super) constraint: &'a SqlNamedConstraint,
}

pub(super) fn declared<'a>(
    root: &Path,
    facts: &[&'a SqlSchemaFileFacts],
    of: impl Fn(&'a SqlSchemaFileFacts) -> &'a [SqlNamedConstraint],
) -> Vec<Declared<'a>> {
    facts
        .iter()
        .enumerate()
        .flat_map(|(place, file)| {
            let rel = relative_slash_path(root, &file.path);
            of(file).iter().map(move |constraint| Declared {
                order: (place, constraint.line.max(1)),
                file: rel.clone(),
                lines: declared_lines(file, constraint.line),
                constraint,
            })
        })
        .collect()
}

/// Every foreign key and check of a table: its name, where it was declared, and whether it is valid.
fn constraints(
    relation: &SchemaRelation,
) -> impl Iterator<Item = (&str, &no_mistakes_postgres_sql::SchemaProvenance, bool)> {
    let keys = relation
        .foreign_keys
        .values()
        .filter(|key| key.partition_of.is_none());
    let checks = relation
        .check_constraints
        .values()
        .filter(|check| check.local);
    keys.map(|key| (key.name.as_str(), &key.provenance, key.validated))
        .chain(checks.map(|check| (check.name.as_str(), &check.provenance, check.validated)))
}

/// The table that still holds this constraint, and whether it is valid by now.
pub(super) fn live<'a>(
    history: &'a MigrationHistory,
    adds: &[Declared<'_>],
    add: &Declared<'_>,
) -> Fate<(&'a SchemaRelation, bool)> {
    let Declared {
        file,
        lines,
        constraint,
        ..
    } = add;
    let here: Vec<_> = history
        .relations()
        .flat_map(|relation| constraints(relation).map(move |found| (relation, found)))
        .filter(|(_, (_, at, _))| declared_at(at, file, lines))
        .collect();
    let named = |written: &str| here.iter().find(|(_, (name, ..))| same_name(written, name));
    if let Some((relation, (.., valid))) = named(&constraint.name) {
        return Fate::Live((relation, *valid));
    }
    // One ALTER TABLE can add several constraints. A later rename is certain only when a single
    // constraint of that statement and a single written name are left over.
    let siblings = || {
        adds.iter()
            .filter(|add| add.file == *file && add.constraint.line == constraint.line)
            .map(|add| add.constraint.name.as_str())
    };
    let left: Vec<_> = here
        .iter()
        .filter(|(_, (name, ..))| !siblings().any(|written| same_name(written, name)))
        .collect();
    match left.as_slice() {
        [] => history.fate_of_missing(&constraint.table_name, file, constraint.line),
        [(relation, (.., valid))]
            if siblings().filter(|name| named(name).is_none()).count() == 1 =>
        {
            Fate::Live((relation, *valid))
        }
        _ => Fate::Unknown,
    }
}

/// A rename between the two statements leaves one constraint with two written names.
pub(super) fn validates_renamed(
    history: &MigrationHistory,
    adds: &[Declared<'_>],
    constraint: &SqlNamedConstraint,
) -> bool {
    history.relations().any(|relation| {
        names_table(&constraint.table_name, &relation.schema, &relation.name)
            && constraints(relation).any(|(name, at, valid)| {
                valid
                    && same_name(&constraint.name, name)
                    && adds
                        .iter()
                        .any(|add| declared_at(at, &add.file, &add.lines))
            })
    })
}

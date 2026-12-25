//! Which `NOT VALID` constraints are left once every selected migration has run.
use crate::migration_history::{names_table, same_name, Fate, MigrationHistory, Statement};
use no_mistakes_postgres_sql::{SqlNamedConstraint, SqlSchemaFileFacts};
use no_mistakes_rule_kernel::paths::relative_slash_path;
use std::collections::BTreeMap;
use std::path::Path;

pub(super) struct Declared<'a> {
    /// The file's place in the replay, then the line.
    pub(super) order: (Option<usize>, usize),
    pub(super) file: String,
    /// It only undoes its migration.
    pub(super) rollback: bool,
    statement: Statement,
    pub(super) constraint: &'a SqlNamedConstraint,
}

pub(super) fn declared<'a>(
    root: &Path,
    history: &MigrationHistory,
    facts: &[&'a SqlSchemaFileFacts],
    of: impl Fn(&'a SqlSchemaFileFacts) -> &'a [SqlNamedConstraint],
) -> Vec<Declared<'a>> {
    let mut found = Vec::new();
    for &file in facts {
        let rel = relative_slash_path(root, &file.path);
        found.extend(of(file).iter().map(|constraint| Declared {
            order: (history.place(&rel), constraint.line.max(1)),
            file: rel.clone(),
            rollback: history.only_undoes(&rel, constraint.line.max(1)),
            statement: Statement::at(&rel, file, constraint.line),
            constraint,
        }));
    }
    found
}

/// The statements of each group, in the order of the files.
pub(super) fn grouped<'d, 'a, K: Ord>(
    of: &'d [Declared<'a>],
    key: impl Fn(&'d Declared<'a>) -> K,
) -> BTreeMap<K, Vec<&'d Declared<'a>>> {
    let mut groups = BTreeMap::<K, Vec<_>>::new();
    for declared in of {
        groups.entry(key(declared)).or_default().push(declared);
    }
    groups
}

/// What became of the constraint that `add` declares. `siblings` are the adds on its line.
pub(super) fn live<'a>(
    history: &'a MigrationHistory,
    siblings: &[&Declared<'_>],
    add: &Declared<'_>,
) -> Fate<'a> {
    history.fate(
        &add.statement,
        |record| same_name(&add.constraint.name, record.name),
        |record| {
            siblings
                .iter()
                .any(|other| same_name(&other.constraint.name, record.name))
        },
    )
}

/// A rename between the two statements leaves one constraint with two written names.
pub(super) fn validates_renamed(
    history: &MigrationHistory,
    adds: &[Declared<'_>],
    constraint: &SqlNamedConstraint,
) -> bool {
    history.recorded().any(|record| {
        record.validated
            && names_table(&constraint.table_name, record.table.0, record.table.1)
            && same_name(&constraint.name, record.name)
            && adds.iter().any(|add| add.statement.declares(&record))
    })
}

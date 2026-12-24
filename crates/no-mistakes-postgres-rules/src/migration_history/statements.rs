//! What each statement names, to tell which objects an unproven statement leaves alone.
use super::{names_table, same_migration, same_name};
use no_mistakes_postgres_sql::{
    OpaqueSchemaStatement, SqlSchemaEventKind, SqlSchemaFileFacts, SqlSchemaTableMutation,
};
use std::collections::BTreeMap;

/// Names by file and line. An empty name stands for any object.
type Names = BTreeMap<(String, usize), Vec<String>>;

#[derive(Default)]
pub(super) struct StatementNames {
    dropped_indexes: Names,
    altered: Names,
    /// Tables that a `DROP COLUMN` or `DROP CONSTRAINT` names, with its file.
    reduced: Vec<(String, String)>,
    created: Vec<String>,
}

impl StatementNames {
    pub(super) fn collect(files: &[(&str, &SqlSchemaFileFacts)]) -> Self {
        let mut names = Self::default();
        for (file, facts) in files {
            for drop in &facts.dropped_indexes {
                let name = drop.name.rsplit('.').next().unwrap_or_default();
                add(&mut names.dropped_indexes, file, drop.line, name);
            }
            for event in &facts.schema_events {
                let name = event.altered_relation().unwrap_or_default();
                add(&mut names.altered, file, event.line, name);
                match &event.kind {
                    SqlSchemaEventKind::CreateTable(create) => {
                        let table = &create.table;
                        names.created.push(match &table.schema {
                            Some(schema) => format!("{schema}.{}", table.name),
                            None => table.name.clone(),
                        });
                    }
                    SqlSchemaEventKind::AlterTable {
                        table,
                        mutation:
                            SqlSchemaTableMutation::DropColumns { .. }
                            | SqlSchemaTableMutation::DropConstraint { .. },
                        ..
                    } => names.reduced.push(((*file).to_owned(), table.name.clone())),
                    _ => {}
                }
            }
        }
        names
    }

    /// Whether the migration that declares something on a table also drops from that table.
    pub(super) fn may_roll_back(&self, file: &str, table: &str) -> bool {
        self.reduced
            .iter()
            .any(|(at, name)| same_name(name, table) && same_migration(at, file))
    }

    /// Two statements that create one table may belong to two databases.
    pub(super) fn created_twice(&self, schema: &str, name: &str) -> bool {
        let same = |written: &&String| names_table(written, schema, name);
        self.created.iter().filter(same).nth(1).is_some()
    }

    pub(super) fn drop_other_index(&self, statement: &OpaqueSchemaStatement, index: &str) -> bool {
        only_others(&self.dropped_indexes, statement, index)
    }

    /// Replay doubts every table when it does not know the one that an `ALTER` names.
    pub(super) fn alter_other(&self, statement: &OpaqueSchemaStatement, table: &str) -> bool {
        statement.target.is_none() && only_others(&self.altered, statement, table)
    }
}

fn add(names: &mut Names, file: &str, line: usize, name: &str) {
    names
        .entry((file.to_owned(), line.max(1)))
        .or_default()
        .push(name.to_owned());
}

fn only_others(names: &Names, statement: &OpaqueSchemaStatement, wanted: &str) -> bool {
    names
        .get(&(statement.file.clone(), statement.line))
        .is_some_and(|names| {
            let may_be = |name: &String| name.is_empty() || same_name(name, wanted);
            !names.iter().any(may_be)
        })
}

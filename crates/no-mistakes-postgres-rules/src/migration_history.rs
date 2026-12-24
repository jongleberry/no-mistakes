//! What the replayed migrations left of a table, foreign key or constraint that a file declares.
use no_mistakes_postgres_sql::{
    OpaqueSchemaStatement, SchemaCoverageCategory, SchemaProvenance, SchemaRelation, SchemaState,
    SqlSchemaFileFacts,
};
use no_mistakes_rule_kernel::paths::relative_slash_path;
use std::collections::BTreeSet;
use std::path::Path;

mod cache;
mod statements;
mod steps;
pub use cache::HistoryCache;
use statements::StatementNames;
pub(crate) use steps::same_migration;

pub(crate) struct MigrationHistory {
    state: SchemaState,
    files: Vec<String>,
    default_search_path: bool,
    statements: StatementNames,
}

pub(crate) enum Fate<T> {
    Live(T),
    Removed,
    /// Replay did not see the table, or cannot prove what happened to it.
    Unknown,
}

/// A statement whose effect the replay cannot prove, with the declaration it leaves undecided.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct HistoryGap {
    pub file: String,
    pub line: usize,
    pub object: String,
}

impl MigrationHistory {
    fn replay(root: &Path, files: &[&SqlSchemaFileFacts]) -> Self {
        let relative: Vec<_> = files
            .iter()
            .map(|file| relative_slash_path(root, &file.path))
            .collect();
        let named: Vec<_> = relative
            .iter()
            .map(String::as_str)
            .zip(files.iter().copied())
            .collect();
        Self {
            statements: StatementNames::collect(&named),
            state: SchemaState::from_named_files(&named),
            files: relative.clone(),
            default_search_path: files.iter().all(|file| file.search_path_changes.is_empty()),
        }
    }

    pub(crate) fn relations(&self) -> impl Iterator<Item = &SchemaRelation> {
        self.state.relations.values()
    }

    /// Finds a declaration that is no longer live: `Removed` needs a later migration that drops
    /// it from a table whose constraints are all known, or that drops the table. A drop in the
    /// same migration may be its rollback.
    pub(crate) fn fate_of_missing<T>(&self, table: &str, file: &str, line: usize) -> Fate<T> {
        let mut known = self
            .relations()
            .filter(|relation| names_table(table, &relation.schema, &relation.name))
            .peekable();
        let removed = if known.peek().is_some() {
            known.all(|relation| {
                relation.coverage.constraints.is_proven()
                    && !self.created_twice(relation)
                    && !self.statements.may_roll_back(file, &relation.name)
            })
        } else {
            let dropped = &self.state.dropped_tables;
            dropped.iter().any(|((schema, name), at)| {
                names_table(table, schema, name)
                    && !same_migration(&at.file, file)
                    && !self.statements.created_twice(schema, name)
                    && self.order(&at.file, at.line) >= self.order(file, line)
            })
        };
        if removed {
            Fate::Removed
        } else {
            Fate::Unknown
        }
    }

    /// The statements that leave the indexes of a table unproven, in migration order; `None`
    /// when no statement is on record.
    pub(crate) fn index_doubts(
        &self,
        relation: &SchemaRelation,
    ) -> Vec<Option<&OpaqueSchemaStatement>> {
        if relation.coverage.indexes.is_proven() {
            return Vec::new();
        }
        let mut recorded = self
            .state
            .opaque_statements
            .iter()
            .filter(|statement| {
                statement
                    .categories
                    .contains(&SchemaCoverageCategory::Indexes)
                    && statement.target.as_ref().is_none_or(|(schema, name)| {
                        *schema == relation.schema && *name == relation.name
                    })
            })
            .peekable();
        if recorded.peek().is_none() {
            return vec![None];
        }
        recorded
            .filter(|statement| !self.statements.alter_other(statement, &relation.name))
            .map(Some)
            .collect()
    }

    /// Two statements that create one table may belong to two databases.
    pub(crate) fn created_twice(&self, relation: &SchemaRelation) -> bool {
        self.statements
            .created_twice(&relation.schema, &relation.name)
    }

    /// Whether a statement only drops indexes of other names.
    pub(crate) fn drops_other(&self, statement: &OpaqueSchemaStatement, index: &str) -> bool {
        self.statements.drop_other_index(statement, index)
    }

    /// The file's place in migration order, then the line.
    fn order(&self, file: &str, line: usize) -> (Option<usize>, usize) {
        (self.files.iter().position(|name| name == file), line)
    }

    /// `public.items` and `items` are one table while no migration changes the search path.
    pub(crate) fn table_key<'a>(&self, table: &'a str) -> &'a str {
        match table.strip_prefix("public.") {
            Some(name) if self.default_search_path => name,
            _ => table,
        }
    }
}

pub(crate) fn names_table(written: &str, schema: &str, name: &str) -> bool {
    match written.rsplit_once('.') {
        Some((qualifier, last)) => same_name(qualifier, schema) && same_name(last, name),
        None => same_name(written, name),
    }
}

pub(crate) fn same_name(written: &str, name: &str) -> bool {
    written.trim_matches('"').eq_ignore_ascii_case(name)
}

/// The lines that replay records for the constraints of the statement on `line`: a constraint
/// often starts on a later line than its `ALTER TABLE` or `CREATE TABLE`.
pub(crate) fn declared_lines(facts: &SqlSchemaFileFacts, line: usize) -> BTreeSet<usize> {
    let statement = facts
        .schema_events
        .iter()
        .filter(|event| event.line == line);
    statement
        .flat_map(|event| event.constraint_lines())
        .chain([line.max(1)])
        .collect()
}

pub(crate) fn declared_at(at: &SchemaProvenance, file: &str, lines: &BTreeSet<usize>) -> bool {
    at.file == file && lines.contains(&at.line)
}

/// Statements that already have a parse diagnostic of their own.
pub(crate) fn diagnosed(root: &Path, files: &[&SqlSchemaFileFacts]) -> BTreeSet<(String, usize)> {
    files
        .iter()
        .flat_map(|file| {
            let rel = relative_slash_path(root, &file.path);
            file.unanalyzable_statements
                .iter()
                .map(move |statement| (rel.clone(), statement.line))
        })
        .collect()
}

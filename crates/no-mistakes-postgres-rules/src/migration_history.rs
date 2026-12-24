//! What the replayed migrations left of a table, foreign key or constraint that a file declares.
use no_mistakes_postgres_sql::{
    OpaqueSchemaStatement, SchemaCoverageCategory, SchemaProvenance, SchemaRelation, SchemaState,
    SqlSchemaFileFacts,
};
use no_mistakes_rule_kernel::paths::relative_slash_path;
use std::collections::BTreeSet;
use std::path::Path;

mod cache;
mod recorded;
mod rollbacks;
mod statements;
mod steps;
pub use cache::HistoryCache;
pub(crate) use recorded::{Fate, Recorded, Statement};
use rollbacks::Rollbacks;
use statements::StatementNames;
pub(crate) use steps::same_migration;

pub(crate) struct MigrationHistory {
    state: SchemaState,
    default_search_path: bool,
    statements: StatementNames,
    rollbacks: Rollbacks,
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
        let rollbacks = Rollbacks::find(&named);
        let forward: Vec<_> = named
            .iter()
            .map(|(file, facts)| rollbacks.forward(file, facts))
            .collect();
        let forward: Vec<_> = relative
            .iter()
            .map(String::as_str)
            .zip(forward.iter().map(AsRef::as_ref))
            .collect();
        Self {
            statements: StatementNames::collect(&forward),
            state: SchemaState::from_named_files(&forward),
            rollbacks,
            default_search_path: files.iter().all(|file| file.search_path_changes.is_empty()),
        }
    }

    pub(crate) fn relations(&self) -> impl Iterator<Item = &SchemaRelation> {
        self.state.relations.values()
    }

    /// Whether a statement only undoes its migration. The replay left it out.
    pub(crate) fn only_undoes(&self, file: &str, line: usize) -> bool {
        self.rollbacks.contains(file, line)
    }

    /// Whether a removal may be the rollback of the migration that made the object, or come
    /// from another database. Then it does not show that the object is gone.
    pub(crate) fn is_rollback(
        &self,
        declared: &SchemaProvenance,
        removed: &SchemaProvenance,
        table: (&str, &str),
        name: &str,
    ) -> bool {
        same_migration(&declared.file, &removed.file)
            || self.statements.added_before(removed, table, name)
            || self.statements.created_twice(table)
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
        self.doubts(relation, SchemaCoverageCategory::Indexes)
    }

    /// Whether no uncertain statement can have validated or replaced the constraint `name`.
    pub(crate) fn constraint_is_proven(&self, relation: &SchemaRelation, name: &str) -> bool {
        relation.coverage.constraints.is_proven()
            || self
                .doubts(relation, SchemaCoverageCategory::Constraints)
                .into_iter()
                .all(|doubt| doubt.is_some_and(|it| self.statements.validate_others(it, name)))
    }

    fn doubts(
        &self,
        relation: &SchemaRelation,
        category: SchemaCoverageCategory,
    ) -> Vec<Option<&OpaqueSchemaStatement>> {
        let mut recorded = self
            .state
            .opaque_statements
            .iter()
            .filter(|statement| {
                statement.categories.contains(&category)
                    && statement.target.as_ref().is_none_or(|(schema, name)| {
                        *schema == relation.schema && *name == relation.name
                    })
            })
            .peekable();
        if recorded.peek().is_none() {
            return vec![None];
        }
        recorded
            .filter(|statement| !self.statements.change_other(statement, &relation.name))
            .map(Some)
            .collect()
    }

    /// Whether a statement only drops indexes of other names.
    pub(crate) fn drops_other(&self, statement: &OpaqueSchemaStatement, index: &str) -> bool {
        self.statements.drop_other_index(statement, index)
    }

    /// Whether a statement can only take indexes away.
    pub(crate) fn only_drops(&self, statement: &OpaqueSchemaStatement) -> bool {
        self.statements.only_drop_indexes(statement)
    }

    /// The place of a file in the order of the replay.
    pub(crate) fn place(&self, file: &str) -> Option<usize> {
        self.state.migration_order.iter().position(|it| it == file)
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

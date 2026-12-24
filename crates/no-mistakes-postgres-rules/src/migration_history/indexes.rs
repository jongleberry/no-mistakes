//! Which statements may have taken an index away.
use super::MigrationHistory;
use no_mistakes_postgres_sql::{
    OpaqueSchemaStatement, SchemaCoverageCategory, SchemaIndex, SchemaProvenance, SchemaRelation,
};

impl MigrationHistory {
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

    /// Whether `index` is still there after a statement: it removes nothing, it only drops
    /// indexes of other names, or it only drops indexes and ran before this one was made.
    pub(crate) fn keeps(&self, statement: &OpaqueSchemaStatement, index: &SchemaIndex) -> bool {
        let at = (statement.file.as_str(), statement.line);
        self.removes_nothing(statement)
            || self.statements.drop_other_index(statement, &index.name)
            || (self.only_drops(statement) && self.moved.precedes(at, index))
    }

    /// The drop that may have removed `index` under a name that it was given since.
    pub(crate) fn dropped_since(
        &self,
        relation: &SchemaRelation,
        index: &SchemaIndex,
    ) -> Option<(&str, usize)> {
        self.moved.may_have_dropped(relation, index)
    }

    /// The statement that puts the drop of `index` at `at` in doubt.
    pub(crate) fn may_be_back<'a>(
        &'a self,
        index: &SchemaIndex,
        at: &'a SchemaProvenance,
    ) -> Option<(&'a str, usize)> {
        if self.moved.may_have_spared(index, at) {
            return Some((&at.file, at.line));
        }
        self.moved.may_have_replaced(index, at)
    }

    /// Whether a statement leaves every index and constraint in place. Nobody knows what its
    /// block does when that also runs a text that nobody can read.
    pub(super) fn removes_nothing(&self, statement: &OpaqueSchemaStatement) -> bool {
        let at = (statement.file.as_str(), statement.line);
        statement.removes_nothing() && !self.moved.beside_unread(at)
    }

    /// Whether a statement can only take indexes away.
    pub(crate) fn only_drops(&self, statement: &OpaqueSchemaStatement) -> bool {
        self.statements.only_drop_indexes(statement)
    }
}

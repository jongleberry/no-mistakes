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
        statement.removes_nothing()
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

    /// Whether a `DROP INDEX IF EXISTS` may have missed `index`, which had another name by then.
    pub(crate) fn may_have_spared(&self, index: &SchemaIndex, at: &SchemaProvenance) -> bool {
        self.moved.may_have_spared(index, at)
    }

    /// Whether a statement can only take indexes away.
    pub(crate) fn only_drops(&self, statement: &OpaqueSchemaStatement) -> bool {
        self.statements.only_drop_indexes(statement)
    }
}

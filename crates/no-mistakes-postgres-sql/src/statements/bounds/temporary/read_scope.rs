use super::{view_relations, SqlBoundQuery, SqlViewReads, TemporaryRelations};
use sqlparser::ast::Statement;

impl TemporaryRelations {
    pub(in crate::statements) fn may_shadow(&self, name: &str) -> bool {
        !self.state.relations.is_empty() && self.state.possible_temporary(name).is_some()
    }

    /// Relation names are enough to track temporary view lifetimes without a row-bound projection.
    pub(in crate::statements) fn view_relation_reads(
        &self,
        statement: &Statement,
    ) -> Option<SqlViewReads> {
        let Statement::CreateView(view) = statement else {
            return None;
        };
        (!self.state.relations.is_empty()).then(|| SqlViewReads {
            query: SqlBoundQuery::default(),
            names: view_relations::names(&view.query),
        })
    }
}

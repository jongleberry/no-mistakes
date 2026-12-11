use super::{view_relations, SqlBoundQuery, SqlViewReads, State, TemporaryRelations};
use crate::statement_facts::SqlPossibleTemporary;
use sqlparser::ast::Statement;

impl TemporaryRelations {
    pub(in crate::statements) fn for_catalog_reads() -> Self {
        Self {
            state: State {
                retain_uncertain_shadows: true,
                ..State::default()
            },
            ..Self::default()
        }
    }

    pub(in crate::statements) fn possible_temporary(
        &self,
        name: &str,
    ) -> Option<SqlPossibleTemporary> {
        if self.state.relations.is_empty() {
            return None;
        }
        self.state.possible_temporary(name)
    }

    /// Relation names are enough to track temporary view lifetimes without a row-bound projection.
    pub(in crate::statements) fn view_relation_reads(
        &self,
        statement: &Statement,
    ) -> Option<SqlViewReads> {
        let Statement::CreateView(view) = statement else {
            return None;
        };
        Some(SqlViewReads {
            query: SqlBoundQuery::default(),
            names: view_relations::names(&view.query),
        })
    }
}

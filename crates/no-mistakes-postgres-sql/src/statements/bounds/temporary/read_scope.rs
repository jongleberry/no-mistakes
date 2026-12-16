use super::{view_relations, SqlBoundQuery, SqlViewReads, State, TemporaryRelations};
use crate::statement_facts::SqlPossibleTemporary;
use sqlparser::ast::Statement;

impl TemporaryRelations {
    // EXECUTE may rebind operators under a different search path.
    pub(in crate::statements) fn for_prepare(&self) -> Self {
        let mut scope = self.clone();
        scope.state.pg_catalog_first = false;
        scope
    }

    pub(in crate::statements) fn mark_ddl_gap(&mut self) {
        self.state.ddl_gap = true;
    }

    pub(in crate::statements) fn pending_ddl(&self) -> crate::statement_facts::PendingDdl {
        let mut pending = self.state.pending_ddl.clone();
        pending.views = self.state.physical_views.keys().cloned().collect();
        pending.implicit_path =
            !self.state.unknown_path && self.state.search_path.as_ref().is_none_or(Vec::is_empty);
        pending.restored_default = self.state.search_path.as_ref().is_some_and(Vec::is_empty);
        pending
    }

    pub(in crate::statements) fn count_relation(&self, name: String) -> Option<String> {
        if crate::decoded_parts(&name).len() >= 2 {
            return Some(name);
        }
        // Direct pending mutations are checked after default-path resolution.
        match self.state.search_path.as_deref() {
            Some([schema, ..]) => Some(format!(
                "{}.{name}",
                crate::idents::relation_part_key(schema)
            )),
            _ if self.state.temp_first => Some(name),
            _ => None,
        }
    }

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

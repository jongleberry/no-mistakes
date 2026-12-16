use super::{view_relations, SqlBoundQuery, SqlViewReads, State, TemporaryRelations};
use crate::statement_facts::SqlPossibleTemporary;
use sqlparser::ast::Statement;

impl TemporaryRelations {
    // A surviving permanent view can refill a vacancy. Do not allow a
    // skipped CREATE to replace previously established table evidence.
    pub(super) fn restore_view_presence(&mut self, name: &str) {
        use crate::idents::{relation_part_key, relation_suffix_key};
        use crate::statement_facts::SqlRelationPresence as Presence;
        let presence = &mut self.state.pending_ddl.presence;
        let qualified;
        let mut name = name;
        if relation_suffix_key(name) == name && !self.state.unknown_path {
            if let Some(schema) = self
                .state
                .search_path
                .as_deref()
                .and_then(|path| path.first())
            {
                qualified = format!("{}.{name}", relation_part_key(schema));
                name = &qualified;
            } else if let Some(keys) = self.state.namesakes.get(name) {
                // The engine supplies the default path after statement extraction.
                for key in keys {
                    if presence.get(key) == Some(&Presence::Absent) {
                        std::sync::Arc::make_mut(presence)
                            .insert(key.clone(), Presence::DefaultViewCandidate);
                    }
                }
            }
        }
        if presence.get(name) == Some(&Presence::Absent) {
            std::sync::Arc::make_mut(presence).insert(name.to_owned(), Presence::Occupied);
        }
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

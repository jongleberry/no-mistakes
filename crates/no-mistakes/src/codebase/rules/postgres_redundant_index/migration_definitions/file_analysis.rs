use super::{
    index_effects::LiveDefinitions,
    search_path::SearchPath,
    table_parents::TableParents,
};
use crate::codebase::postgres::SqlSchemaFileFacts;
use no_mistakes_postgres_sql::types::SqlMigrationDefinitionEvent as Event;

pub(super) enum FileAnalysis {
    Complete,
    Incomplete,
    UnknownSearchPath,
}

impl FileAnalysis {
    pub(super) fn prepare(
        file: &SqlSchemaFileFacts,
        live: &mut LiveDefinitions<'_>,
        parents: &mut TableParents,
        transaction_parents: &mut Option<TableParents>,
        search_path: &mut SearchPath,
    ) -> Self {
        let analysis = Self::classify(file);
        if let Some(invalidate_path) = analysis.path_barrier() {
            live.clear();
            *parents = TableParents::unknown();
            *transaction_parents = None;
            if invalidate_path {
                search_path.invalidate();
            } else {
                search_path.barrier();
            }
        }
        analysis
    }

    fn classify(file: &SqlSchemaFileFacts) -> Self {
        let settings = file
            .setting_uses
            .iter()
            .filter(|setting| setting.name.eq_ignore_ascii_case("search_path"))
            .count();
        let modeled = file
            .definition_events
            .iter()
            .filter(|event| {
                matches!(
                    event,
                    Event::SearchPath {
                        assignment: true,
                        ..
                    }
                )
            })
            .count();
        if settings > modeled || (!file.unanalyzable_statements.is_empty() && modeled != 0) {
            Self::UnknownSearchPath
        } else if !file.unanalyzable_statements.is_empty() {
            Self::Incomplete
        } else {
            Self::Complete
        }
    }

    fn path_barrier(&self) -> Option<bool> {
        match self {
            Self::Complete => None,
            Self::Incomplete => Some(false),
            Self::UnknownSearchPath => Some(true),
        }
    }

    pub(super) fn permits(&self, identity_known: bool) -> bool {
        matches!(self, Self::Complete) && identity_known
    }
}

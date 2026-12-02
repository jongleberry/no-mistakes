use super::{index_effects::LiveDefinitions, search_path::SearchPath, table_parents::TableParents};
use no_mistakes_postgres_sql::types::SqlMigrationDefinitionEvent as Event;
use no_mistakes_postgres_sql::SqlSchemaFileFacts;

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

    pub(super) fn permits_relation(&self, qualified: bool, path: &SearchPath) -> bool {
        self.permits(qualified || path.known())
    }
}

pub(super) fn end_transaction(
    live: &mut LiveDefinitions<'_>,
    parents: &mut TableParents,
    original_parents: &mut Option<TableParents>,
    chain: bool,
    rolled_back: bool,
) {
    if rolled_back {
        live.clear();
        *parents = original_parents
            .take()
            .unwrap_or_else(TableParents::unknown);
    }
    *original_parents = chain.then(|| parents.clone());
}

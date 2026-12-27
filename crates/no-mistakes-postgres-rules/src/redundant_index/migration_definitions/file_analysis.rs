use super::{search_path::SearchPath, session::Session, table_parents::TableParents};
use no_mistakes_postgres_sql::types::SqlMigrationDefinitionEvent as Event;
use no_mistakes_postgres_sql::SqlSchemaFileFacts;

pub(super) enum FileAnalysis {
    Complete,
    Projected,
    Incomplete,
    UnknownSearchPath,
}

impl FileAnalysis {
    pub(super) fn prepare(
        file: &SqlSchemaFileFacts,
        session: &mut Session<'_>,
        projected: bool,
    ) -> Self {
        if projected {
            return Self::Projected;
        }
        let analysis = Self::classify(file);
        if let Some(invalidate_path) = analysis.path_barrier() {
            session.clear_definitions();
            session.parents = TableParents::unknown();
            session.invalidate_transactions();
            if invalidate_path {
                session.search_path.invalidate();
            } else {
                session.search_path.barrier();
            }
        }
        if !file.unanalyzable_statements.is_empty() {
            session.temporaries.forget();
        }
        analysis
    }

    /// Unparsed statements may follow a `DISCARD TEMP` in the same file.
    pub(super) fn finish(file: &SqlSchemaFileFacts, session: &mut Session<'_>) {
        if !file.unanalyzable_statements.is_empty() {
            session.temporaries.forget();
        }
    }

    fn classify(file: &SqlSchemaFileFacts) -> Self {
        // Policies inspect SET in both directions. Definition events only
        // model forward SQL, so compare them with settings from the same lines.
        let settings = file
            .setting_uses
            .iter()
            .filter(|setting| setting.name.eq_ignore_ascii_case("search_path"))
            .filter(|setting| {
                !file
                    .rollback_lines
                    .iter()
                    .any(|lines| lines.contains(&setting.line))
            })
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
            Self::Complete | Self::Projected => None,
            Self::Incomplete => Some(false),
            Self::UnknownSearchPath => Some(true),
        }
    }

    pub(super) fn permits(&self, identity_known: bool) -> bool {
        matches!(self, Self::Complete | Self::Projected) && identity_known
    }

    pub(super) fn permits_relation(&self, qualified: bool, path: &SearchPath) -> bool {
        self.permits(qualified || path.known())
    }
}

use super::replay::{replay_files, IndexSession};
use super::{SchemaState, SqlSchemaFileFacts};

impl SchemaState {
    pub(in crate::schema_state) fn allocate_index_order(&mut self) -> usize {
        let order = self.next_index_order;
        self.next_index_order += 1;
        order
    }

    /// Replay migration files ordered by `sort_sql_files` on their slash-normalized `path`.
    pub fn from_migration_files(files: &[&SqlSchemaFileFacts]) -> Self {
        let owned: Vec<(String, &SqlSchemaFileFacts)> = files
            .iter()
            .map(|facts| {
                (
                    no_mistakes_invocation::RepoPath::slash_os_display(&facts.path),
                    *facts,
                )
            })
            .collect();
        let pairs: Vec<(&str, &SqlSchemaFileFacts)> = owned
            .iter()
            .map(|(path, facts)| (path.as_str(), *facts))
            .collect();
        Self::from_named_files(&pairs)
    }

    /// Replay migration files using explicit slash-normalized relative paths.
    pub fn from_named_files(files: &[(&str, &SqlSchemaFileFacts)]) -> Self {
        replay_files(files, None)
    }

    /// Replay surviving index origins using the runner's connection and
    /// transaction boundaries. General schema replay remains file-local.
    pub fn for_index_comparison(
        files: &[(&str, &SqlSchemaFileFacts)],
        shared: bool,
        wrap_each_file: bool,
    ) -> Self {
        replay_files(
            files,
            Some(IndexSession {
                shared,
                wrap_each_file,
            }),
        )
    }

    pub(crate) fn retarget_opaque_statements(
        &mut self,
        old: &(String, String),
        new: &(String, String),
    ) {
        for statement in &mut self.opaque_statements {
            if statement.target.as_ref() == Some(old) {
                statement.target = Some(new.clone());
            }
        }
    }
}

use crate::postgres::{EmbeddedSqlOptions, SqlSchemaFileFacts, SqlStatementFileFacts};
use crate::CheckFactMapPostgresExt as _;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use std::path::Path;

// A recorded read/parse failure is tolerated; a missing demand remains an error.
pub(in super::super) fn postgres_readable_schema<'a>(
    facts: &'a CheckFactMap,
    path: &Path,
) -> anyhow::Result<Option<&'a SqlSchemaFileFacts>> {
    facts.postgres().readable_schema(path)
}

pub(in super::super) fn postgres_readable_statements<'a>(
    facts: &'a CheckFactMap,
    path: &Path,
    profile: Option<&EmbeddedSqlOptions>,
) -> anyhow::Result<Option<&'a [SqlStatementFileFacts]>> {
    facts.postgres().readable_statements(path, profile)
}

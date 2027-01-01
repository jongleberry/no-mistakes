use crate::CheckFactMapPostgresExt as _;
use no_mistakes_core::codebase::check_facts::CheckFactMap;

pub(in super::super) fn postgres_fragments<'a>(
    facts: &'a CheckFactMap,
    path: &std::path::Path,
    profile: &crate::postgres::EmbeddedSqlOptions,
) -> anyhow::Result<&'a [crate::postgres::prepared::PreparedSqlFragment]> {
    facts.postgres().fragments(path, profile)
}

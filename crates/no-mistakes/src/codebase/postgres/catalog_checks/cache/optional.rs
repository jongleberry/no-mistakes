use super::{migration_state, Projections};
use crate::codebase::postgres::catalog_checks::{CatalogCheckInputs, Reports, Scope};
use crate::codebase::postgres::normalize_schema_catalog_path;
use anyhow::Result;
use no_mistakes_invocation::RepoPath;
use std::io::ErrorKind;

impl Projections {
    // Choose the same projection, gap policy and database-only skips as a
    // catalog-free request. SourceStore shares both successful and failed
    // reads with the loader. A malformed or unreadable file still goes to it.
    pub(in crate::codebase::postgres::catalog_checks) fn omit_missing_supplement(
        &mut self,
        scope: &mut Scope,
        input: &CatalogCheckInputs<'_>,
        reports: &mut Reports,
    ) -> Result<bool> {
        if scope.path.is_empty() || input.request.connection_env.is_some() {
            return Ok(false);
        }
        let relative = normalize_schema_catalog_path(&scope.path)?;
        let path = RepoPath::resolve_native_path(input.root, &relative);
        if input
            .sources
            .read_path(&path)
            .is_err_and(|error| error.kind() == ErrorKind::NotFound)
            && !migration_state(input.root, input.facts, &mut self.states, &scope.migrations)?
                .migration_order
                .is_empty()
        {
            reports.missing_supplement(&RepoPath::slash_os_display(&relative));
            scope.path.clear();
            return Ok(true);
        }
        Ok(false)
    }
}

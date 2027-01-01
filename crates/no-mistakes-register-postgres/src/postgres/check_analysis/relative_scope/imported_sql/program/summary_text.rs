//! The fixed-shape summary fill of an imported helper.

use super::Shared;
use crate::postgres::embedded::helpers::{ImportedSite, SiteKind};
use crate::postgres::{EmbeddedSqlOptions, RecoveredSql};
use crate::CheckFileFactsPostgresExt as _;
use std::path::{Path, PathBuf};

impl<R: FnMut(&str, &Path) -> Option<PathBuf>> Shared<'_, R> {
    /// The fixed-shape summary of an imported helper, which fills a hole with
    /// exactly one text and says nothing about where a fragment argument goes.
    pub(super) fn summary_text(
        &mut self,
        options: &EmbeddedSqlOptions,
        from: &Path,
        site: &ImportedSite,
    ) -> Option<RecoveredSql> {
        // An import may be a fragment the summary would bind as a value: only
        // running the helper with the settled export reads what it holds.
        let blocked = site
            .args
            .iter()
            .any(|arg| arg.holds_fragment() || arg.holds_hidden() || arg.holds_imported());
        if site.kind != SiteKind::Sql || blocked {
            return None;
        }
        let (origin, local) = self.find(from, &site.local, None)?;
        if origin == from {
            return None;
        }
        let (_, embedded) = self
            .files
            .get(&origin)?
            .postgres()
            .embedded_sql
            .iter()
            .find(|(known, _)| known.as_ref() == options)?;
        embedded
            .exported_helpers
            .get(&local)?
            .fill(site, &origin, from)
    }
}

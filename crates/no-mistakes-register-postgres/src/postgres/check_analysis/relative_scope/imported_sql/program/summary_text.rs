//! The fixed-shape summary fill of an imported helper.

use super::{frame, Filled, Shared};
use crate::postgres::embedded::helpers::{ImportedSite, SiteKind};
use crate::postgres::{EmbeddedSqlOptions, RecoveredSql, SiteArg};
use crate::CheckFileFactsPostgresExt as _;
use std::path::{Path, PathBuf};

impl<R: FnMut(&str, &Path) -> Option<PathBuf>> Shared<'_, R> {
    /// Only the helper result itself, never a suffix, escaped value, or
    /// property of the result. Reuse the same resolved binding and profile.
    pub(in super::super) fn bound_return(
        &mut self,
        options: &EmbeddedSqlOptions,
        from: &Path,
        site: &ImportedSite,
    ) -> Option<Filled> {
        if site.constant.is_some()
            || site.member.is_some()
            || !site.given.is_empty()
            || site.args.iter().any(|arg| {
                matches!(arg, SiteArg::Builder)
                    || arg.holds_fragment()
                    || arg.holds_hidden()
                    || arg.holds_imported()
            })
            || !site.value_used
        {
            return None;
        }
        let (origin, local) = self.find(from, &site.local, None)?;
        // Ordinary imported calls have already gone through fragment
        // settlement. A refusal there must not become a plain value here.
        if origin != from && site.kind != SiteKind::BoundReturn {
            return None;
        }
        let program = frame::helper_program(self, options, &origin, &local)?;
        let mut text = program.bound_return()?;
        if origin != from {
            text = text.with_source_file(&origin);
        }
        Some(Filled {
            texts: vec![text],
            contributes_sql: true,
            replaces_base: false,
        })
    }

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

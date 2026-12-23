//! Fills every hole of one executor call.

use super::program::Shared;
use crate::codebase::postgres::{
    splice_imported_sql_grouped, EmbeddedSqlCall, EmbeddedSqlOptions, PendingImportedSql,
    MAX_EMBEDDED_SQL_VARIANTS, MAX_FROZEN_OBJECT_SQL_VARIANTS,
};
use crate::fx::FxHashMap;
use std::path::{Path, PathBuf};

pub(super) fn complete_call(
    shared: &mut Shared<'_, impl FnMut(&str, &Path) -> Option<PathBuf>>,
    path: &Path,
    profile: usize,
    options: &EmbeddedSqlOptions,
    pending: &PendingImportedSql,
) -> Option<(EmbeddedSqlCall, Vec<u32>)> {
    let mut holes = FxHashMap::default();
    let mut replaced = FxHashMap::default();
    let mut lines = Vec::new();
    for (index, site) in &pending.sites {
        let filled = shared.fill(profile, options, path, site)?;
        if filled.contributes_sql {
            lines.push(site.line);
        }
        if let Some((_, literal)) = site.base().filter(|_| filled.replaces_base) {
            replaced.insert(*index, literal.sql.clone());
        }
        holes.insert(*index, filled.texts);
    }
    let budget = if pending
        .sites
        .iter()
        .all(|(_, site)| site.member.is_some() && site.constant.is_none())
    {
        MAX_FROZEN_OBJECT_SQL_VARIANTS
    } else {
        MAX_EMBEDDED_SQL_VARIANTS
    };
    let call = splice_imported_sql_grouped(
        &pending.template,
        &holes,
        &replaced,
        &pending.correlation,
        budget,
    )?;
    Some((call, lines))
}

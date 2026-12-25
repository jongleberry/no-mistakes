//! Fills a hole that names an exported immutable string constant or const record entry.

use super::program::{Filled, Shared};
use crate::codebase::postgres::embedded::helpers::{
    split::with_origin_entry, ImportedSite, SiteKind,
};
use crate::codebase::postgres::embedded::walk::resolve::functions::provenance::RecoveredSql;
use crate::codebase::postgres::EmbeddedSqlOptions;
use std::path::{Path, PathBuf};

#[path = "constants_poison.rs"]
mod poison;
pub(super) use poison::{collect_poisoned_records, RecordPoison};

pub(super) fn const_record<R: FnMut(&str, &Path) -> Option<PathBuf>>(
    shared: &mut Shared<'_, R>,
    options: &EmbeddedSqlOptions,
    from: &Path,
    site: &ImportedSite,
) -> Option<Filled> {
    let (origin, local) = shared.find(from, &site.local, site.member.as_deref())?;
    if origin == from || shared.record_poison.contains(&origin, &local) {
        return None;
    }
    let (_, embedded) = shared
        .files
        .get(&origin)?
        .postgres()
        .embedded_sql
        .iter()
        .find(|(known, _)| known == options)?;
    let record = embedded.exported_const_records.get(&local)?;
    let text = record.lookup(&site.args)?;
    let sql = RecoveredSql {
        origins: vec![0; text.len()],
        sql: text.to_owned(),
        line: record.line,
        positions: Vec::new(),
        invocations: Default::default(),
    };
    let sql = with_origin_entry(sql).with_source_file(&origin);
    Some(Filled {
        texts: vec![sql],
        contributes_sql: true,
        replaces_base: false,
    })
}

/// The fill of a hole written at the executor's call. The executor binds the
/// value, so the text only differs when the export is proven to be a fragment:
/// a package the repository does not hold, a barrel re-export that resolves to
/// one, a calculation, an array or object of plain values, an enum member or a
/// `let` are all bound values. A relation hole keeps the identifier marker:
/// PostgreSQL cannot bind a relation name, however the export is shaped.
fn constant_hole<R: FnMut(&str, &Path) -> Option<PathBuf>>(
    shared: &mut Shared<'_, R>,
    options: &EmbeddedSqlOptions,
    from: &Path,
    site: &ImportedSite,
) -> Option<RecoveredSql> {
    let marker = || {
        let sql = if site.kind == SiteKind::ConstantRelationHole {
            crate::codebase::postgres::embedded::internal_placeholder(1)
        } else {
            crate::codebase::postgres::embedded::internal_bind(1)
        };
        RecoveredSql {
            origins: vec![0; sql.len()],
            sql,
            line: site.line,
            positions: Vec::new(),
            invocations: Default::default(),
        }
    };
    let Some((origin, local)) = shared.find(from, &site.local, site.member.as_deref()) else {
        return Some(marker());
    };
    if origin == from {
        return Some(marker());
    }
    let Some((_, embedded)) = shared.files.get(&origin).and_then(|facts| {
        facts
            .postgres()
            .embedded_sql
            .iter()
            .find(|(known, _)| known == options)
    }) else {
        return Some(marker());
    };
    match embedded.exported_constants.get(&local) {
        Some(constant) if constant.fragment => None,
        _ => Some(marker()),
    }
}

pub(super) fn recovered<R: FnMut(&str, &Path) -> Option<PathBuf>>(
    shared: &mut Shared<'_, R>,
    options: &EmbeddedSqlOptions,
    from: &Path,
    site: &ImportedSite,
) -> Option<RecoveredSql> {
    // The executor binds every ordinary hole value that is not proven to be a
    // fragment; in a relation position the same scalar stays identifier text.
    // Only an export that is, holds or may be one leaves the call unresolved.
    if matches!(
        site.kind,
        SiteKind::ConstantHole | SiteKind::ConstantRelationHole
    ) {
        return constant_hole(shared, options, from, site);
    }
    let (origin, local) = shared.find(from, &site.local, site.member.as_deref())?;
    // The name was not an import of another module. A same-file const is
    // inlined during the walk, so this hole has nothing to fill.
    if origin == from {
        return None;
    }
    let (_, embedded) = shared
        .files
        .get(&origin)?
        .postgres()
        .embedded_sql
        .iter()
        .find(|(known, _)| known == options)?;
    let constant = embedded.exported_constants.get(&local)?;
    // A const export fixes the binding, not the builder object's contents.
    // Another importer can mutate it after this per-file export snapshot.
    if constant.fragment {
        return None;
    }
    let sql = constant.sql.clone();
    // Preserve legacy named-import locations for profiles without exact origin demand.
    let sql = if site.member.is_some() || options.exact_constant_origins {
        with_origin_entry(sql)
    } else {
        sql
    };
    Some(sql.with_source_file(&origin))
}

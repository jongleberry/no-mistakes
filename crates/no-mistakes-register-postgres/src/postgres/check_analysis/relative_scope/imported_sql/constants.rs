//! Fills a hole that names an exported immutable string constant or const record entry.

use super::program::{Filled, Shared};
use crate::postgres::embedded::helpers::{
    inserted::{imported, pinned_in_module},
    split::with_origin_entry,
    ImportedSite, SiteKind,
};
use crate::postgres::embedded::walk::resolve::functions::provenance::RecoveredSql;
use crate::postgres::EmbeddedSqlOptions;
use crate::CheckFileFactsPostgresExt as _;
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
        .find(|(known, _)| known.as_ref() == options)?;
    let record = embedded.exported_const_records.get(&local)?;
    let text = record.lookup(&site.args)?;
    let sql = pinned_in_module(text, record.line, &origin);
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
            crate::postgres::embedded::internal_placeholder(1)
        } else {
            crate::postgres::embedded::internal_bind(1)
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
            .find(|(known, _)| known.as_ref() == options)
    }) else {
        return Some(marker());
    };
    match embedded.exported_constants.get(&local) {
        Some(constant) if shared.may_be_fragment(options, &origin, constant) => None,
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
        .find(|(known, _)| known.as_ref() == options)?;
    let constant = embedded.exported_constants.get(&local)?;
    // A const export fixes the binding, not the builder object's contents.
    // Another importer can mutate it after this per-file export snapshot.
    if constant.fragment
        && (site.constant != Some(true)
            || site.kind != SiteKind::Sql
            || site.member.is_some()
            || constant.sql.sql.is_empty()
            || !embedded.static_fragments.contains(&local)
            || !shared.static_append(&origin, &local))
    {
        return None;
    }
    if site.kind == SiteKind::ExecutorText && constant.numeric {
        return None;
    }
    let sql = constant.sql.clone();
    // Without exact origin demand, a named import's unmapped text reads from the inserting line.
    Some(if site.member.is_some() || options.exact_constant_origins {
        with_origin_entry(sql).with_source_file(&origin)
    } else {
        imported(sql, &origin, site.line)
    })
}

impl<R: FnMut(&str, &Path) -> Option<PathBuf>> Shared<'_, R> {
    /// A file alone cannot distinguish a namespace scalar from a fragment.
    /// Require a resolved namespace and an explicit scalar fact. Missing facts
    /// and further indirection leave the original fragment guard in place.
    pub(super) fn may_be_fragment(
        &mut self,
        options: &EmbeddedSqlOptions,
        origin: &Path,
        constant: &crate::postgres::embedded::helpers::ExportedConstant,
    ) -> bool {
        let Some((root, member)) = constant.member_read.as_deref() else {
            return constant.fragment;
        };
        let Some((module, name)) = self.find(origin, root, Some(member)) else {
            return true;
        };
        module == origin
            || self
                .files
                .get(&module)
                .and_then(|facts| {
                    facts
                        .postgres()
                        .embedded_sql
                        .iter()
                        .find(|(known, _)| known.as_ref() == options)
                })
                .and_then(|(_, facts)| facts.exported_constants.get(&name))
                .is_none_or(|selected| selected.fragment)
    }
}

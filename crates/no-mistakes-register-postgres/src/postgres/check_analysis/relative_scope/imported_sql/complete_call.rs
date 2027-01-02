//! Fills every hole of one executor call.

use super::program::Shared;
use crate::postgres::embedded::helpers::sentinel;
use crate::postgres::{
    assumes_a_value, splice_imported_sql_grouped, EmbeddedSqlCall, EmbeddedSqlOptions,
    PendingImportedSql, SiteKind, MAX_EMBEDDED_SQL_VARIANTS, MAX_FROZEN_OBJECT_SQL_VARIANTS,
};
use no_mistakes_core::fx::{FxHashMap, FxHashSet};
use std::path::{Path, PathBuf};

/// Completes the call while keeping unknown structure conservative.
///
/// Proven value holes bind at the executor exactly as they do in a direct
/// template. When the strict reading fails, values are read as scalars, but
/// then no helper may destructure a parameter or be given a fragment to read.
/// An object with unknown properties may still carry one, and the run fails
/// when the callee reads it. A call that needs both stays unresolved: one part
/// of it would hide what the other could not read.
pub(super) fn complete_call(
    shared: &mut Shared<'_, impl FnMut(&str, &Path) -> Option<PathBuf>>,
    path: &Path,
    profile: usize,
    options: &EmbeddedSqlOptions,
    pending: &PendingImportedSql,
    failed: &mut Option<Box<str>>,
) -> Option<(EmbeddedSqlCall, Vec<u32>)> {
    shared.strict = true;
    let proven = fill_holes(shared, path, profile, options, pending, failed)
        .filter(|(call, _)| !assumes_a_value(call));
    if proven.is_some() {
        return proven;
    }
    let failures = std::mem::take(&mut shared.failures);
    shared.strict = false;
    *failed = None;
    let call = fill_holes(shared, path, profile, options, pending, failed);
    if call.is_none() {
        shared.failures.extend(failures);
    }
    call
}

fn fill_holes(
    shared: &mut Shared<'_, impl FnMut(&str, &Path) -> Option<PathBuf>>,
    path: &Path,
    profile: usize,
    options: &EmbeddedSqlOptions,
    pending: &PendingImportedSql,
    failed: &mut Option<Box<str>>,
) -> Option<(EmbeddedSqlCall, Vec<u32>)> {
    let mut holes = FxHashMap::default();
    let mut replaced = FxHashMap::default();
    let mut lines = Vec::new();
    let relation_sites = if pending
        .sites
        .iter()
        .any(|(_, site)| site.kind == SiteKind::ConstantHole)
    {
        relation_constant_sites(&pending.template)
    } else {
        FxHashSet::default()
    };
    for (index, site) in &pending.sites {
        let contextual = if site.kind == SiteKind::ConstantHole && relation_sites.contains(index) {
            let mut copied = site.clone();
            copied.kind = SiteKind::ConstantRelationHole;
            Some(copied)
        } else {
            None
        };
        let site = contextual.as_ref().unwrap_or(site);
        let bound = || {
            pending.template.sql_text.as_ref() == Some(&sentinel::encode(*index))
                && pending.template.variants.is_empty()
                && pending.sites.len() == 1
        };
        let filled = if site.kind == SiteKind::BoundReturn {
            shared.bound_return(options, path, site)
        } else {
            shared
                .fill_given(profile, options, path, site, &pending.sites)
                .or_else(|| {
                    (site.kind == SiteKind::Sql && bound()).then_some(())?;
                    shared.bound_return(options, path, site)
                })
        };
        let Some(filled) = filled else {
            *failed = site.input_name();
            return None;
        };
        if filled.contributes_sql {
            lines.push(site.line);
        }
        if let Some((_, literal)) = site.base().filter(|_| filled.replaces_base) {
            replaced.insert(*index, literal.sql.clone());
        }
        holes.insert(*index, filled.texts);
    }
    // A wide frozen string lookup is one choice, never a license to
    // multiply several independent helper results past the usual cap.
    let wide_lookup = holes.len() == 1
        && holes
            .values()
            .any(|texts| texts.len() > MAX_EMBEDDED_SQL_VARIANTS);
    let budget = if wide_lookup
        || pending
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

/// Hole-site indexes whose marker does not stand in a value position in any
/// template alternative: a relation or column name keeps identifier text,
/// because PostgreSQL cannot parse a bind there.
fn relation_constant_sites(template: &EmbeddedSqlCall) -> FxHashSet<usize> {
    let mut out = FxHashSet::default();
    if let Some(sql) = &template.sql_text {
        note_relation_sites(sql, &mut out);
    }
    for variant in &template.variants {
        note_relation_sites(&variant.sql_text, &mut out);
    }
    out
}

fn note_relation_sites(sql: &str, out: &mut FxHashSet<usize>) {
    for (range, site) in sentinel::find_all(sql) {
        if !sentinel::value_position(&sql[..range.start]) {
            out.insert(site);
        }
    }
}

/// Keep proof failures separate from completed SQL. Only the final attempt
/// can identify an unresolved import, since the first may be too strict.
type BySpan = FxHashMap<(u32, u32), (bool, Option<Box<str>>)>;
#[derive(Default)]
pub(super) struct Gaps(FxHashMap<(PathBuf, usize), BySpan>);

impl Gaps {
    pub(super) fn record(
        &mut self,
        path: &Path,
        profile: usize,
        span: (u32, u32),
        limited: bool,
        name: Option<Box<str>>,
    ) {
        if limited || name.is_some() {
            self.0
                .entry((path.to_owned(), profile))
                .or_default()
                .insert(span, (limited, name));
        }
    }

    pub(super) fn apply(self, files: &mut super::FileIdMap<super::CheckFileFacts>) {
        use crate::CheckFileFactsPostgresExt as _;
        for ((path, profile), gaps) in self.0 {
            let embedded = files.get_mut(&path).unwrap().embedded_mut(profile);
            for (call, span) in embedded.calls.iter_mut().zip(&embedded.call_spans) {
                if let Some((limited, name)) = gaps.get(span) {
                    call.forms_limit_exceeded |= *limited;
                    if name.is_some() {
                        call.unresolved_input.clone_from(name);
                    }
                }
            }
        }
    }
}

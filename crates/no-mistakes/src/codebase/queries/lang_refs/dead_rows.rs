//! Which declarations of a file no other file uses, and which of them unread code
//! could still use.
use super::{load, view, PreparedLangContext};
use crate::codebase::queries::diagnostics::QueryDiagnostics;
use anyhow::Result;
use std::collections::BTreeSet;
use std::path::Path;

pub(crate) struct DeadExportRow {
    pub name: String,
    pub referenced: bool,
    pub importer_count: usize,
    /// No use is known, but one cannot be ruled out.
    pub uncertain: bool,
}

pub(crate) struct DeadExportRows {
    pub file: String,
    pub rows: Vec<DeadExportRow>,
    pub diagnostics: QueryDiagnostics,
}

pub(crate) fn language_dead_rows(
    file: &Path,
    names: &[String],
    root: Option<&Path>,
    config: Option<&Path>,
) -> Result<Option<DeadExportRows>> {
    let Some(view) = load::prepare_file(file, root, config)? else {
        return Ok(None);
    };
    Ok(Some(build_dead_rows(&view, names)))
}

pub(crate) fn language_dead_rows_with_prepared(
    file: &Path,
    names: &[String],
    prepared: PreparedLangContext<'_>,
) -> Result<Option<DeadExportRows>> {
    let Some(view) = load::prepare_file_with_prepared(file, prepared)? else {
        return Ok(None);
    };
    Ok(Some(build_dead_rows(&view, names)))
}

fn build_dead_rows(view: &view::View, names: &[String]) -> DeadExportRows {
    let mut wanted = if names.is_empty() {
        view.declarations.clone()
    } else {
        names.to_vec()
    };
    wanted.sort();
    wanted.dedup();
    let mut rows: Vec<_> = wanted
        .into_iter()
        .map(|name| {
            let importer_count = view.reference_files(&name).len();
            DeadExportRow {
                referenced: importer_count > 0,
                importer_count,
                uncertain: false,
                name,
            }
        })
        .collect();
    let unused = rows.iter().filter(|row| !row.referenced);
    let unused: Vec<_> = unused.map(|row| row.name.as_str()).collect();
    let (diagnostics, uncertain) = view.gaps(&unused);
    for row in &mut rows {
        row.uncertain = uncertain.contains(&row.name);
    }
    DeadExportRows {
        file: view.rel_file.clone(),
        rows,
        diagnostics,
    }
}

impl view::View {
    /// What could not be read: whole files, and what could use one of `names`,
    /// which have no known use. Returns the names that this concerns too.
    pub(super) fn gaps(&self, names: &[&str]) -> (QueryDiagnostics, BTreeSet<String>) {
        let mut gaps = QueryDiagnostics::operational_gaps(&self.root, &self.unread_files());
        let facts = self.as_ref_facts();
        let mut uncertain = BTreeSet::new();
        let mut includes = BTreeSet::new();
        for name in names {
            let possible = facts.possible_uses(&self.abs_file, name);
            if !possible.is_empty() {
                uncertain.insert(name.to_string());
            }
            includes.extend(possible);
        }
        for include in includes {
            gaps.record_unread_include(&include.file, &self.root, include.message());
        }
        (gaps, uncertain)
    }
}

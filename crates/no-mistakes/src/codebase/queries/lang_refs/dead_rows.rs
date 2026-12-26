//! Which declarations of a file no other file uses, and which of them unread code
//! could still use.
use super::kind::Frontend;
use super::unread_uses::UnreadUses;
use super::{load, view, PreparedLangContext};
use crate::codebase::queries::diagnostics::QueryDiagnostics;
use anyhow::Result;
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
    build_dead_rows(&view, names).map(Some)
}

pub(crate) fn language_dead_rows_with_prepared(
    file: &Path,
    names: &[String],
    prepared: PreparedLangContext<'_>,
) -> Result<Option<DeadExportRows>> {
    let Some(view) = load::prepare_file_with_prepared(file, prepared)? else {
        return Ok(None);
    };
    build_dead_rows(&view, names).map(Some)
}

fn build_dead_rows(view: &view::View, names: &[String]) -> Result<DeadExportRows> {
    // Other frontends can omit bindings such as Python module assignments.
    // Imported Rust names may also come from a wildcard re-export.
    let declared: crate::fx::FxHashSet<_> = view.declarations.iter().collect();
    if !names.is_empty()
        && view.frontend() == Frontend::Rust
        && view.imports.is_empty()
        && !view.unread_files().contains(&view.abs_file)
    {
        if let Some(name) = names.iter().find(|name| !declared.contains(*name)) {
            anyhow::bail!("{} exports no `{name}`", view.rel_file);
        }
    }
    let mut wanted = if names.is_empty() {
        view.declarations.clone()
    } else {
        names.to_vec()
    };
    wanted.sort();
    wanted.dedup();
    let mut unread = UnreadUses::new(view);
    let rows = wanted
        .into_iter()
        .map(|name| {
            let users = view.reference_files(&name);
            let more = unread.add(&view.abs_file, &name, &users);
            DeadExportRow {
                referenced: !users.is_empty(),
                importer_count: users.len(),
                uncertain: users.is_empty() && (more || !declared.contains(&name)),
                name,
            }
        })
        .collect();
    Ok(DeadExportRows {
        file: view.rel_file.clone(),
        rows,
        diagnostics: unread.diagnostics(),
    })
}

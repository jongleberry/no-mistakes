use super::{kind, lines, rust_selection, unread_uses, view, view_meta, CallSiteRow, CallSiteRows};
use anyhow::{bail, Result};

pub(super) fn build_call_rows(view: &view::View, export_name: &str) -> Result<CallSiteRows> {
    let mut selection = rust_selection::Selection::resolve(view, export_name);
    if selection.candidates.is_empty() && !view.declarations.iter().any(|name| name == export_name)
    {
        bail!("`{export_name}` is not a declaration of {}", view.rel_file);
    }
    let mut unread = unread_uses::UnreadUses::new(view);
    let mut site_lines: std::collections::BTreeMap<std::path::PathBuf, Option<u32>> =
        std::collections::BTreeMap::new();
    super::walk::references(
        view,
        export_name,
        &mut selection,
        &mut unread,
        |path, current_file, current_name, selection| {
            let found_line = selection.paths.get(path).copied().or_else(|| {
                view_meta::capture_line(&view.facts, path, current_file, current_name).or_else(
                    || {
                        if view.frontend() == kind::Frontend::Rust {
                            lines::first_name_line(&view.sources, path, current_name)
                        } else {
                            Some(lines::reference_line(&view.sources, path, current_name))
                        }
                    },
                )
            });
            site_lines
                .entry(path.to_owned())
                .and_modify(|prev| {
                    *prev = match (*prev, found_line) {
                        (Some(a), Some(b)) => Some(a.min(b)),
                        (Some(a), None) => Some(a),
                        (None, Some(b)) => Some(b),
                        (None, None) => None,
                    };
                })
                .or_insert(found_line);
        },
    );
    let mut sites: Vec<CallSiteRow> = site_lines
        .into_iter()
        .map(|(path, line)| CallSiteRow {
            file: crate::codebase::queries::shared::rel_str(&path, &view.root),
            line: line.unwrap_or(1),
        })
        .collect();
    sites.sort_by(|left, right| (&left.file, left.line).cmp(&(&right.file, right.line)));
    Ok(CallSiteRows {
        file: view.rel_file.clone(),
        sites,
        selection,
        diagnostics: unread.diagnostics(),
    })
}

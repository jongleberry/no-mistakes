use super::{
    kind, lines, python_receivers, rust_selection, unread_uses, view, view_meta, CallSiteRow,
    CallSiteRows,
};
use anyhow::{bail, Result};

pub(super) fn build_call_rows(view: &view::View, export_name: &str) -> Result<CallSiteRows> {
    let mut selection = rust_selection::Selection::resolve(view, export_name);
    let receivers = python_receivers::method_matches(view, export_name);
    if selection.candidates.is_empty()
        && !view.declarations.iter().any(|name| name == export_name)
        && receivers.is_none()
    {
        bail!("`{export_name}` is not a declaration of {}", view.rel_file);
    }
    let mut receiver_lines = std::collections::BTreeMap::new();
    for use_ in receivers
        .as_ref()
        .into_iter()
        .flat_map(|(_, matches)| matches.certain.iter())
        .filter(|use_| use_.file != view.abs_file)
    {
        receiver_lines
            .entry(use_.file.clone())
            .and_modify(|line: &mut u32| *line = (*line).min(use_.line))
            .or_insert(use_.line);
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
            let receiver_line = receiver_lines.get(path).copied();
            let reference_line = if view.frontend() == kind::Frontend::Python {
                view_meta::capture_line(&view.facts, path, current_file, current_name)
            } else {
                selection.paths.get(path).copied()
            };
            let proven_line =
                if view.frontend() == kind::Frontend::Python && export_name.contains('.') {
                    receiver_line
                } else {
                    match (receiver_line, reference_line) {
                        (Some(left), Some(right)) => Some(left.min(right)),
                        (Some(line), None) | (None, Some(line)) => Some(line),
                        (None, None) => None,
                    }
                };
            let found_line = proven_line.or_else(|| {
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
    let (proven, mut possible) = super::receivers::split_candidates(view, export_name);
    for path in proven {
        if let std::collections::btree_map::Entry::Vacant(entry) = site_lines.entry(path) {
            let line = lines::reference_line(&view.sources, entry.key(), export_name);
            entry.insert(Some(line));
        }
    }
    possible.retain(|path| !site_lines.contains_key(path));
    for path in &possible {
        site_lines.insert(
            path.clone(),
            Some(lines::reference_line(&view.sources, path, export_name)),
        );
    }
    let mut sites: Vec<CallSiteRow> = site_lines
        .into_iter()
        .map(|(path, line)| CallSiteRow {
            file: crate::codebase::queries::shared::rel_str(&path, &view.root),
            line: line.unwrap_or(1),
            possible: possible.contains(&path),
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

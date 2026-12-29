use super::{kind::Frontend, load, rust_selection::Selection, unread_uses::UnreadUses, view::View};
use crate::codebase::symbols::SymbolLocation;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};

pub(super) fn references(
    view: &View,
    symbol: &str,
    selection: &mut Selection,
    unread: &mut UnreadUses<'_>,
    mut record: impl FnMut(&Path, &Path, &str, &Selection),
) -> (BTreeMap<PathBuf, usize>, Vec<SymbolLocation>) {
    let mut caller_depths: BTreeMap<PathBuf, usize> = BTreeMap::new();
    let name = symbol
        .rsplit_once("::")
        .filter(|_| !selection.candidates.is_empty())
        .map_or(symbol, |(_, n)| n);
    let mut queue = VecDeque::from([(view.abs_file.clone(), name.to_string(), 0usize)]);
    let mut visited = BTreeSet::from([(view.abs_file.clone(), name.to_string())]);
    let mut exports = Vec::new();
    while let Some((current_file, current_name, depth)) = queue.pop_front() {
        let refs = if depth == 0 {
            if selection.candidates.is_empty() {
                view.reference_files(&current_name)
            } else {
                selection.paths.keys().cloned().collect()
            }
        } else {
            view.reference_files_from(&current_file, &current_name)
        };
        unread.add(&current_file, &current_name, &refs);
        for path in refs
            .into_iter()
            .filter(|p| p != &view.abs_file)
            .chain(std::iter::once(current_file.clone()))
        {
            if path != current_file {
                record(&path, &current_file, &current_name, selection);
                caller_depths
                    .entry(path.clone())
                    .and_modify(|prev| *prev = (*prev).min(depth + 1))
                    .or_insert(depth + 1);
            }
            if !selection.includes_free() || view.frontend() != Frontend::Rust {
                continue;
            }
            if depth > 0 && path != current_file && !selection.candidates.is_empty() {
                selection.add_alias_references(view, &path, &current_name);
            }
            let aliases = super::view_meta::rust_re_exports_of(
                &view.facts,
                &path,
                &current_file,
                &current_name,
            );
            for (alias, re_line) in aliases {
                exports.push(SymbolLocation {
                    file: load::rel(&path, &view.root),
                    symbol: alias.clone(),
                    line: re_line,
                    kind: "re-export",
                });
                if visited.insert((path.clone(), alias.clone())) {
                    queue.push_back((path.clone(), alias, depth + 1));
                }
            }
        }
    }
    (caller_depths, exports)
}

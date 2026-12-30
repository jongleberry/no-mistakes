//! Only explicit item matching needs the lexical names. Keep the physical
//! inventory for source ownership, default items and visibility checks.
use super::DotnetProjectFacts;
use crate::codebase::ts_source::SourceStore;
use crate::fx::FxHashSet;
use std::borrow::Cow;
use std::path::{Path, PathBuf};

pub(super) fn candidates<'a>(
    files: &'a [PathBuf],
    sources: Option<&SourceStore>,
) -> Cow<'a, [PathBuf]> {
    let mut items = Cow::Borrowed(files);
    let Some(links) = sources
        .and_then(|s| s.plan_links.get())
        .filter(|l| !l.directory_links.is_empty())
    else {
        return items;
    };
    let targets: FxHashSet<_> = links
        .directory_links
        .iter()
        .filter_map(|link| links.links.get(link).map(PathBuf::as_path))
        .collect();
    for file in files {
        if file.ancestors().skip(1).any(|dir| targets.contains(dir)) {
            let aliases = links.directory_aliases(file);
            if !aliases.is_empty() {
                items.to_mut().extend(aliases);
            }
        }
    }
    items
}

pub(super) fn project(
    facts: &mut DotnetProjectFacts,
    visible: &FxHashSet<&Path>,
    sources: Option<&SourceStore>,
) {
    let Some(links) = sources
        .and_then(|s| s.plan_links.get())
        .filter(|l| !l.directory_links.is_empty())
    else {
        return;
    };
    for files in [&mut facts.copied_files, &mut facts.compile_files] {
        let mut targets = Vec::new();
        files.retain(|path| {
            if visible.contains(path.as_path()) {
                return true;
            }
            let paths = links.project_walk(path, false, |link| {
                facts.item_links.insert(link.to_owned());
            });
            if paths.is_empty() {
                return true;
            }
            targets.extend(paths.into_iter().filter(|p| visible.contains(p.as_path())));
            false
        });
        files.extend(targets);
    }
}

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
    project_links(facts, visible, links);
}

pub(super) fn project_links(
    facts: &mut DotnetProjectFacts,
    visible: &FxHashSet<&Path>,
    links: &crate::codebase::dependencies::graph::LinkedInputs,
) {
    let mut project = |path: &Path| {
        if visible.contains(path) {
            return None;
        }
        let paths = links.project_walk(path, false, |link| {
            facts.item_links.insert(link.to_owned());
        });
        (!paths.is_empty()).then(|| paths.into_iter().filter(|p| visible.contains(p.as_path())))
    };
    for inputs in [&mut facts.copied_files, &mut facts.build_inputs] {
        let mut targets = Vec::new();
        inputs.retain(|path| {
            let Some(paths) = project(path) else {
                return true;
            };
            targets.extend(paths);
            false
        });
        inputs.extend(targets);
    }

    let mut additions = Vec::new();
    facts.compile_files.retain(|path| {
        let Some(paths) = project(path) else {
            return true;
        };
        let speculative = facts.speculative_files.remove(path);
        let widened = facts.widened_compile_files.remove(path);
        let removed = facts.uncertain_removed_files.remove(path);
        additions.extend(paths.map(|target| (target, speculative, widened, removed)));
        false
    });
    // Multiple spellings can denote one file. A definite include wins over
    // any possible one, and a literal possibility wins over a widened one.
    for (target, speculative, widened, removed) in additions {
        let new = facts.compile_files.insert(target.clone());
        if !speculative {
            facts.speculative_files.remove(&target);
            facts.widened_compile_files.remove(&target);
            facts.uncertain_removed_files.remove(&target);
        } else if new || facts.speculative_files.contains(&target) {
            facts.speculative_files.insert(target.clone());
            if !widened {
                facts.widened_compile_files.remove(&target);
            } else if new {
                facts.widened_compile_files.insert(target.clone());
            }
            if removed {
                facts.uncertain_removed_files.insert(target);
            }
        }
    }
}

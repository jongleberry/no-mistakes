use super::{relative_string, Diagnostic, FileFacts, Severity};
use crate::server_routes::{mounts::ResolvedMount, Framework};
#[path = "autoload/prefix.rs"]
mod prefix;
use prefix::{directory_prefix, is_hook, is_index, plugin_enabled};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub(super) fn resolve(
    root: &Path,
    facts: &HashMap<PathBuf, FileFacts>,
    resolver: &dyn crate::codebase::ts_resolver::ImportResolution,
    mounts: &mut Vec<ResolvedMount>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let registrations: Vec<_> = facts
        .iter()
        .flat_map(|(source, file)| file.autoloads.iter().map(move |load| (source, load)))
        .collect();
    if registrations.is_empty() {
        return;
    }
    let (candidates, indexed) = group_candidates(
        facts,
        registrations.iter().map(|(_, load)| load.dir.as_deref()),
    );
    let imported: std::collections::HashSet<_> = facts
        .iter()
        .filter(|(path, _)| {
            path.ancestors()
                .any(|dir| candidates.contains_key(&Some(dir)))
        })
        .flat_map(|(path, file)| {
            file.imports
                .iter()
                .filter_map(move |i| resolver.resolve(&i.source, path))
        })
        .collect();
    for (source, load) in registrations {
        let mut affected_files = std::collections::BTreeSet::new();
        for &(path, child, folder) in &candidates[&load.dir.as_deref()] {
            // An opaque directory provides no ownership evidence across
            // independent applications in sibling source trees.
            if path == source
                || (load.dir.is_none()
                    && source.parent().is_some_and(|base| !path.starts_with(base)))
            {
                continue;
            }
            let relative = load
                .dir
                .as_ref()
                .and_then(|dir| folder.strip_prefix(dir).ok());
            // An index excludes sibling modules. A mount without a path
            // also prevents the graph's unmounted local-path fallback.
            let enabled = plugin_enabled(child);
            let sibling = indexed.contains(folder) && !is_index(path);
            if sibling && imported.contains(path) && !is_hook(path) && enabled != Some(false) {
                affected_files.insert(relative_string(root, path));
            }
            let skipped = sibling || is_hook(path) || enabled == Some(false);
            let prefix = load
                .options
                .as_ref()
                .filter(|_| !skipped && enabled.is_some())
                .and_then(|opts| directory_prefix(relative?, opts, child));

            let bindings: std::collections::HashSet<_> = child
                .routes
                .iter()
                .map(|site| &site.binding)
                .chain(child.autoloads.iter().map(|nested| &nested.parent))
                .collect();
            for binding in bindings {
                if child.bindings.get(binding).is_some_and(|b| {
                    !matches!(b.framework, Framework::Heuristic | Framework::Fastify)
                }) {
                    continue;
                }
                let prefix = prefix.clone().filter(|_| {
                    child
                        .plugin_receiver
                        .as_ref()
                        .is_none_or(|receiver| receiver == binding)
                });
                if !skipped && prefix.is_none() {
                    affected_files.insert(relative_string(root, path));
                }
                mounts.push(ResolvedMount {
                    parent_file: source.clone(),
                    parent: load.parent.clone(),
                    child_file: path.clone(),
                    child: binding.clone(),
                    prefix,
                    requires_parent: true,
                });
            }
        }
        if !affected_files.is_empty() || load.dir.is_none() || load.options.is_none() {
            diagnostics.push(Diagnostic {
                    severity: Severity::Warning,
                    affected_files,
                    file: relative_string(root, source),
                    line: load.line,
                    message: "Cannot resolve Fastify autoload prefix. Use a static directory and literal prefix options."
                    .into(),
                });
        }
    }
}

type Candidates<'a> = HashMap<Option<&'a Path>, Vec<(&'a PathBuf, &'a FileFacts, &'a Path)>>;

fn group_candidates<'a>(
    facts: &'a HashMap<PathBuf, FileFacts>,
    dirs: impl Iterator<Item = Option<&'a Path>>,
) -> (Candidates<'a>, std::collections::HashSet<&'a Path>) {
    let mut candidates: HashMap<_, Vec<_>> = dirs.map(|dir| (dir, Vec::new())).collect();
    let mut indexed = std::collections::HashSet::new();
    for (path, child) in facts {
        let Some(folder) = path.parent() else {
            continue;
        };
        if is_index(path) {
            indexed.insert(folder);
        }
        if child.routes.is_empty() && child.autoloads.is_empty() {
            continue;
        }
        for ancestor in folder.ancestors() {
            if let Some(group) = candidates.get_mut(&Some(ancestor)) {
                group.push((path, child, folder));
            }
        }
        if child.plugin_receiver.is_some() {
            if let Some(group) = candidates.get_mut(&None) {
                group.push((path, child, folder));
            }
        }
    }
    (candidates, indexed)
}

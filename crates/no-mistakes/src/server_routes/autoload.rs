use super::{relative_string, Diagnostic, FileFacts, Severity};
use crate::server_routes::{mounts::ResolvedMount, normalize::join_paths_for_matching, Framework};
use no_mistakes_ts_analysis::server_routes_extract::model::DirectoryOptions;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub(super) fn resolve(
    root: &Path,
    facts: &HashMap<PathBuf, FileFacts>,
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
    for (source, load) in registrations {
        let mut unknown = load.dir.is_none() || load.options.is_none();
        for &(path, child, folder) in &candidates[&load.dir.as_deref()] {
            if path == source {
                continue;
            }
            let relative = load
                .dir
                .as_ref()
                .and_then(|dir| folder.strip_prefix(dir).ok());
            // An index excludes sibling modules. A mount without a path
            // also prevents the graph's unmounted local-path fallback.
            let enabled = plugin_enabled(child);
            let skipped = (indexed.contains(folder) && !is_index(path))
                || is_hook(path)
                || enabled == Some(false);
            let prefix = load
                .options
                .as_ref()
                .filter(|_| !skipped && enabled.is_some())
                .and_then(|opts| directory_prefix(relative?, opts, child));
            unknown |= !skipped && prefix.is_none();
            let bindings: std::collections::HashSet<_> = child
                .route_bindings
                .iter()
                .chain(child.autoloads.iter().map(|nested| &nested.parent))
                .collect();
            for binding in bindings {
                if child
                    .plugin_receiver
                    .as_ref()
                    .is_some_and(|receiver| receiver != binding)
                    || child.bindings.get(binding).is_some_and(|b| {
                        !matches!(b.framework, Framework::Heuristic | Framework::Fastify)
                    })
                {
                    continue;
                }
                mounts.push(ResolvedMount {
                    parent_file: source.clone(),
                    parent: load.parent.clone(),
                    child_file: path.clone(),
                    child: binding.clone(),
                    prefix: prefix.clone(),
                    requires_parent: true,
                });
            }
        }
        if unknown {
            diagnostics.push(Diagnostic {
                    severity: Severity::Warning,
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

fn is_hook(path: &Path) -> bool {
    let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
        return false;
    };
    let name = stem.strip_prefix(['_', '.']).unwrap_or(stem);
    name.eq_ignore_ascii_case("autohooks") || name.eq_ignore_ascii_case("auto_hooks")
}

fn is_index(path: &Path) -> bool {
    path.file_stem()
        .is_some_and(|name| name.eq_ignore_ascii_case("index"))
        && matches!(
            path.extension().and_then(|ext| ext.to_str()),
            Some("ts" | "js" | "mjs" | "cjs" | "mts" | "cts")
        )
}

fn plugin_enabled(child: &FileFacts) -> Option<bool> {
    let mut enabled = Some(true);
    for (owner, value) in &child.plugin_enabled {
        if owner.is_none() || owner == &child.plugin_name {
            if *value == Some(false) {
                return Some(false);
            }
            enabled = enabled.and(*value);
        }
    }
    enabled
}

fn directory_prefix(relative: &Path, opts: &DirectoryOptions, child: &FileFacts) -> Option<String> {
    if !opts.encapsulate {
        return Some(opts.outer.clone());
    }
    let assigned = child
        .plugin_name
        .as_ref()
        .and_then(|name| child.plugin_assignments.get(name));
    let metadata = |name: &str| match assigned
        .and_then(|props| props.get(name))
        .or_else(|| child.plugin_prefixes.get(name))
    {
        Some(value) => value.clone().map(Some),
        None if child.exports.contains_key(name) => None,
        None => Some(None),
    };
    let mut prefix = if let Some(value) = metadata("prefixOverride")? {
        value
    } else {
        let mut base = match &opts.prefix {
            Some(value) => value.clone(),
            None => metadata("autoConfig")?.unwrap_or_default(),
        };
        if base.ends_with('/') {
            base.pop();
        }
        let auto = metadata("autoPrefix")?;
        let mut suffix = String::new();
        if opts.directories && (opts.append || auto.is_none()) {
            for segment in relative {
                suffix = join_paths_for_matching(&suffix, segment.to_str()?);
            }
        }
        if let Some(value) = auto {
            suffix = if suffix.is_empty() {
                value
            } else {
                join_paths_for_matching(&suffix, &value)
            };
        }
        // Autoload concatenates the configured prefix and the selected suffix.
        base.push_str(&suffix);
        base
    };
    if opts.params {
        prefix = if prefix.contains("__") {
            prefix.replace("__", ":")
        } else {
            prefix.replace("/_", "/:")
        };
    }
    Some(join_paths_for_matching(&opts.outer, &prefix))
}

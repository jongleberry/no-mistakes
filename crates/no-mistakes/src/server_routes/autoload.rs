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
    for (source, file) in facts {
        for load in &file.autoloads {
            let mut unknown = load.dir.is_none() || load.options.is_none();
            for (path, child) in facts {
                if path == source || child.routes.is_empty() {
                    continue;
                }
                let Some(folder) = path.parent() else {
                    continue;
                };
                let relative = match &load.dir {
                    Some(dir) => {
                        let Ok(relative) = folder.strip_prefix(dir) else {
                            continue;
                        };
                        relative
                    }
                    // An opaque directory can load exported plugins, but gives
                    // no evidence that unrelated application routes are mounted.
                    None if child.plugin_receiver.is_some() => folder,
                    None => continue,
                };
                let prefix = load
                    .options
                    .as_ref()
                    .filter(|_| load.dir.is_some())
                    .and_then(|opts| directory_prefix(relative, opts, child));
                unknown |= prefix.is_none();
                for binding in &child.route_bindings {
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
                        hono: false,
                    });
                }
            }
            if unknown {
                diagnostics.push(Diagnostic {
                    severity: Severity::Warning,
                    file: relative_string(root, source),
                    line: load.line,
                    message: "Cannot resolve Fastify autoload prefix. Use a static directory and literal prefix options.".into(),
                });
            }
        }
    }
}

fn directory_prefix(relative: &Path, opts: &DirectoryOptions, child: &FileFacts) -> Option<String> {
    let metadata = |name: &str| match child.plugin_prefixes.get(name) {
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
        if let Some(value) = metadata("autoPrefix")? {
            base = join_paths_for_matching(&base, &value);
        } else if opts.directories {
            for segment in relative {
                base = join_paths_for_matching(&base, segment.to_str()?);
            }
        }
        base
    };
    if opts.params {
        prefix = if prefix.contains("__") {
            prefix.replace("__", ":")
        } else {
            prefix.replace("/_", "/:")
        };
    }
    Some(prefix)
}

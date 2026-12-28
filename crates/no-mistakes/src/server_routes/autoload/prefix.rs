use crate::server_routes::{model::FileFacts, normalize::join_paths_for_matching};
use no_mistakes_ts_analysis::server_routes_extract::model::{DirectoryOptions, PluginScope};
use std::path::Path;

pub(super) fn is_hook(path: &Path) -> bool {
    let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
        return false;
    };
    let name = stem.strip_prefix(['_', '.']).unwrap_or(stem);
    name.eq_ignore_ascii_case("autohooks") || name.eq_ignore_ascii_case("auto_hooks")
}

pub(in crate::server_routes::graph) fn is_index(path: &Path) -> bool {
    path.file_stem()
        .is_some_and(|name| name.eq_ignore_ascii_case("index"))
        && matches!(
            path.extension().and_then(|ext| ext.to_str()),
            Some("ts" | "js" | "mjs" | "cjs" | "mts" | "cts")
        )
}

pub(super) fn plugin_enabled(child: &FileFacts) -> Option<bool> {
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

pub(super) fn directory_prefix(
    relative: &Path,
    opts: &DirectoryOptions,
    child: &FileFacts,
) -> Option<String> {
    if !opts.encapsulate || child.plugin_scope == PluginScope::Parent {
        return Some(opts.outer.clone());
    }
    if child.plugin_scope == PluginScope::Unknown {
        return None;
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

// The default script pattern excludes JSX and TSX. Custom discovery options
// stay uncertain so their omitted routes retain a diagnostic.
pub(super) fn unsupported_extension(
    path: &Path,
    load: &no_mistakes_ts_analysis::server_routes_extract::model::Autoload,
) -> bool {
    load.options.is_some()
        && matches!(
            path.extension().and_then(|e| e.to_str()),
            Some("jsx" | "tsx")
        )
}

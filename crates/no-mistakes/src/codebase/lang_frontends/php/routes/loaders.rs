use super::{attributes, children, literal, LangFileFacts, Node};
use crate::codebase::ts_resolver::normalize_path;
use serde_yaml::Value;
use std::path::{Path, PathBuf};

pub(in crate::codebase::lang_frontends::php) struct Load {
    file: PathBuf,
    line: usize,
    directory: PathBuf,
    prefix: Option<String>,
    excluded: bool,
    emit_diagnostic: bool,
}

impl Load {
    fn fallback(file: &Path, root: &Path, line: usize) -> Self {
        Self {
            file: file.to_path_buf(),
            line,
            directory: root.to_path_buf(),
            prefix: None,
            excluded: false,
            emit_diagnostic: false,
        }
    }
}

pub(in crate::codebase::lang_frontends::php) fn from_tree(
    node: Node<'_>,
    source: &str,
    file: &mut LangFileFacts,
) -> super::Details {
    let mut loads = vec![];
    let mut traits = Default::default();
    attributes(node, source, file, &mut traits);
    if let Some(root) = file
        .path
        .ancestors()
        .skip(1)
        .find(|root| config(&file.path, root))
    {
        if node.has_error() {
            file.route_diagnostics
                .push((1, "Cannot parse Symfony routes PHP file".into()));
            loads.push(Load::fallback(&file.path, root, 1));
        }
        php(
            node,
            source,
            root,
            file.path.parent().unwrap_or(root),
            &mut loads,
        );
        finish(&mut loads, &file.path);
    }
    (loads, traits)
}

fn config(path: &Path, root: &Path) -> bool {
    let rel = path.strip_prefix(root).expect("app root");
    rel.starts_with("config/routes") || rel.with_extension("") == Path::new("config/routes")
}

pub(in crate::codebase::lang_frontends::php) fn config_root<'a>(
    path: &Path,
    roots: &'a [PathBuf],
) -> Option<&'a PathBuf> {
    roots
        .iter()
        .filter(|r| path.starts_with(r))
        .max_by_key(|r| r.components().count())
        .filter(|r| config(path, r))
}

pub(in crate::codebase::lang_frontends::php) fn yaml_file(
    file: &mut LangFileFacts,
    source: &str,
    roots: &[PathBuf],
) -> super::Details {
    let path = file.path.clone();
    let mut loads = vec![];
    if let Some(root) = config_root(&path, roots) {
        let dir = path.parent().unwrap_or(root);
        yaml_imports::yaml_source(source, root, dir, file, &mut loads);
        finish(&mut loads, &path);
    }
    (loads, Default::default())
}

fn finish(loads: &mut [Load], path: &Path) {
    for load in loads {
        if load.file.as_os_str().is_empty() {
            load.file = path.to_path_buf();
        }
        if load.line == 0 {
            load.line = 1;
        }
    }
}

fn yaml(data: &Value, root: &Path, dir: &Path, loads: &mut Vec<Load>) {
    let Some(entries) = data.as_mapping() else {
        return;
    };
    for (name, row) in entries {
        if name.as_str().is_some_and(|s| s.starts_with("when@")) {
            yaml(row, root, dir, loads);
            continue;
        }
        let Some(resource) = row.get("resource") else {
            continue;
        };
        let raw = resource.get("path").unwrap_or(resource).as_str();
        if !controller_resource(raw, row.get("type").and_then(Value::as_str)) {
            continue;
        }
        let prefix = row.get("prefix").map_or(Some(""), Value::as_str);
        add(
            root,
            dir,
            raw,
            prefix,
            row.get("exclude").is_some(),
            0,
            loads,
        );
    }
}

#[expect(clippy::too_many_arguments, reason = "one route import fact")]
fn add(
    root: &Path,
    dir: &Path,
    raw: Option<&str>,
    prefix: Option<&str>,
    excluded: bool,
    line: usize,
    loads: &mut Vec<Load>,
) {
    let single_file = raw.is_some_and(|r| r.ends_with(".php"));
    let directory = match raw {
        Some("routing.controllers") => Some(root.to_path_buf()),
        Some(path) if !path.is_empty() && !path.contains(['%', '$', '*', '?', '{', '@', '[']) => {
            Some(normalize_path(&dir.join(path)))
        }
        _ => None,
    };
    let prefix = prefix
        .filter(|p| directory.is_some() && !single_file && !p.contains(['%', '$']))
        .map(str::to_owned);
    loads.push(Load {
        file: PathBuf::new(),
        line,
        directory: directory.unwrap_or_else(|| root.to_path_buf()),
        prefix,
        excluded,
        emit_diagnostic: true,
    });
}

#[path = "php_config.rs"]
mod php_config;
use php_config::php;
#[path = "yaml_imports.rs"]
mod yaml_imports;

// For an untyped resource, the prepared files below the normalized path
// establish directory membership without another filesystem lookup.
fn controller_resource(raw: Option<&str>, kind: Option<&str>) -> bool {
    matches!(kind, Some("attribute" | "annotation"))
        || raw.is_some_and(|r| {
            r == "routing.controllers"
                || r.ends_with('/')
                || (kind.is_none() && !r.starts_with('@') && !r.ends_with(".php"))
        })
}

#[path = "link_loads.rs"]
mod link_loads;
pub(in crate::codebase::lang_frontends::php) use link_loads::link;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "loaders_tests.rs"]
mod tests;

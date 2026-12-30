use super::super::SourceStore;
use super::{attributes, children, literal, LangFileFacts, Node};
use crate::codebase::ts_resolver::normalize_path;
use serde_yaml::Value;
use std::path::{Path, PathBuf};

pub(in crate::codebase::lang_frontends::php) struct Load {
    file: PathBuf,
    line: usize,
    directory: PathBuf,
    prefix: Option<String>,
    emit_diagnostic: bool,
}

impl Load {
    fn fallback(file: &Path, root: &Path, line: usize) -> Self {
        Self {
            file: file.to_path_buf(),
            line,
            directory: root.to_path_buf(),
            prefix: None,
            emit_diagnostic: false,
        }
    }
}

pub(in crate::codebase::lang_frontends::php) fn collect(
    file: &mut LangFileFacts,
    source: &str,
    roots: &[PathBuf],
    sources: &SourceStore,
) -> (Vec<Load>, super::traits::Contributions) {
    let path = file.path.clone();
    let Some(root) = roots
        .iter()
        .filter(|r| path.starts_with(r))
        .max_by_key(|r| r.components().count())
    else {
        return Default::default();
    };
    let rel = path.strip_prefix(root).expect("app root");
    let config =
        rel.starts_with("config/routes") || rel.with_extension("") == Path::new("config/routes");
    let mut loads = vec![];
    let mut traits = Default::default();
    let dir = path.parent().unwrap_or(root);
    if path.extension().is_some_and(|e| e == "php") {
        if let Some(tree) = sources.existing_queue_tree(&path) {
            attributes(tree.root_node(), source, file, &mut traits);
            if config {
                if tree.root_node().has_error() {
                    file.route_diagnostics
                        .push((1, "Cannot parse Symfony routes PHP file".into()));
                    loads.push(Load::fallback(&path, root, 1));
                }
                php(tree.root_node(), source, root, dir, &mut loads);
            }
        }
    } else if config {
        match sources.parse_loaded_positional_yaml(&path, source) {
            Ok(document) => yaml_imports::yaml(&document, root, dir, &mut loads),
            Err(positional_error) => match serde_yaml::from_str::<Value>(source) {
                Ok(data) => yaml(&data, root, dir, &mut loads),
                Err(err) => {
                    let positional_line = match positional_error {
                        crate::codebase::yaml_document::SingleDocumentError::MultipleDocuments(
                            line,
                        ) => line,
                        error => error.syntax_line(),
                    };
                    let line = err
                        .location()
                        .map_or(positional_line, |location| location.line());
                    file.route_diagnostics.push((
                        line,
                        format!("Cannot parse Symfony routes YAML file: {err}"),
                    ));
                    loads.push(Load::fallback(&path, root, line));
                }
            },
        }
    }
    for load in &mut loads {
        if load.file.as_os_str().is_empty() {
            load.file = path.clone();
        }
        if load.line == 0 {
            load.line = 1;
        }
    }
    (loads, traits)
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
    let excluded = excluded || raw.is_some_and(|r| r.ends_with(".php"));
    let directory = match raw {
        Some("routing.controllers") => Some(root.to_path_buf()),
        Some(path) if !path.is_empty() && !path.contains(['%', '$', '*', '?', '{', '@', '[']) => {
            Some(normalize_path(&dir.join(path)))
        }
        _ => None,
    };
    let prefix = prefix
        .filter(|p| directory.is_some() && !excluded && !p.contains(['%', '$']))
        .map(str::to_owned);
    loads.push(Load {
        file: PathBuf::new(),
        line,
        directory: directory.unwrap_or_else(|| root.to_path_buf()),
        prefix,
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

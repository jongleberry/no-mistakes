use super::super::LangFactMap;
use super::{attributes, children, literal, LangFileFacts, Node};
use crate::codebase::{
    lang_frontends::{
        http_evidence::route_pairs_from_facts, http_routes::join_route, NativeRouteFact,
    },
    ts_resolver::normalize_path,
};
use serde_yaml::Value;
use std::path::{Path, PathBuf};

pub(in crate::codebase::lang_frontends::php) struct Load {
    directory: PathBuf,
    prefix: Option<String>,
    excluded: bool,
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
        }
        php(
            node,
            source,
            root,
            file.path.parent().unwrap_or(root),
            &mut loads,
        );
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
    let path = &file.path;
    let mut loads = vec![];
    if let Some(root) = config_root(path, roots) {
        let dir = path.parent().unwrap_or(root);
        match serde_yaml::from_str::<Value>(source) {
            Ok(data) => yaml(&data, root, dir, &mut loads),
            Err(err) => file.route_diagnostics.push((
                err.location().map_or(1, |l| l.line()),
                format!("Cannot parse Symfony routes YAML file: {err}"),
            )),
        }
    }
    (loads, Default::default())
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
        add(root, dir, raw, prefix, row.get("exclude").is_some(), loads);
    }
}

fn add(
    root: &Path,
    dir: &Path,
    raw: Option<&str>,
    prefix: Option<&str>,
    excluded: bool,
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
        directory: directory.unwrap_or_else(|| root.to_path_buf()),
        prefix,
        excluded,
    });
}

#[path = "php_config.rs"]
mod php_config;
use php_config::php;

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

pub(in crate::codebase::lang_frontends::php) fn link(
    facts: &mut LangFactMap,
    loads: Vec<Vec<Load>>,
) {
    for file in facts.files.values_mut().filter(|f| !f.routes.is_empty()) {
        let mut prefixes = std::collections::BTreeSet::new();
        for load in loads
            .iter()
            .flatten()
            .filter(|l| file.path.starts_with(&l.directory))
        {
            if load.prefix.is_none() || load.excluded {
                prefixes.insert("");
                let message = if load.excluded && load.prefix.is_some() {
                    "Symfony route loader prefix may be missing because of exclusions. Keeping both local and prefixed paths."
                } else {
                    "Symfony route loader prefix may be missing. Use a literal directory and prefix."
                };
                file.route_diagnostics
                    .push((file.routes[0].line, message.into()));
            }
            prefixes.insert(load.prefix.as_deref().unwrap_or(""));
        }
        if !prefixes.is_empty() {
            let routes = std::mem::take(&mut file.routes);
            for prefix in prefixes {
                for route in &routes {
                    file.routes.push(NativeRouteFact {
                        path: join_route(Some(prefix), &route.path),
                        ..route.clone()
                    });
                }
            }
        }
        file.route_diagnostics.sort();
        file.route_diagnostics.dedup();
        file.routes.sort();
        file.routes.dedup();
        file.route_handlers = route_pairs_from_facts(&file.routes);
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "loaders_tests.rs"]
mod tests;

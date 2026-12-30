use super::super::{LangFactMap, SourceStore};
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
                php(tree.root_node(), source, root, dir, &mut loads);
            }
        }
    } else if config {
        if let Ok(data) = serde_yaml::from_str::<Value>(source) {
            yaml(&data, root, dir, &mut loads);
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
        if raw != Some("routing.controllers")
            && !matches!(row["type"].as_str(), Some("attribute" | "annotation"))
            && !raw.is_some_and(|r| r.ends_with('/'))
        {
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
        directory: directory.unwrap_or_else(|| root.to_path_buf()),
        prefix,
    });
}

#[path = "php_config.rs"]
mod php_config;
use php_config::config_value;

fn php(node: Node<'_>, source: &str, root: &Path, dir: &Path, loads: &mut Vec<Load>) {
    let name = |n: Node<'_>| {
        n.child_by_field_name("name")
            .map(|s| &source[s.byte_range()])
    };
    let arg = |n: Node<'_>, i| {
        let args = n.child_by_field_name("arguments")?;
        literal(children(children(args).nth(i)?).last()?, source)
    };
    if node.kind() == "scoped_call_expression"
        && name(node) == Some("config")
        && node
            .child_by_field_name("scope")
            .is_some_and(|n| source[n.byte_range()].rsplit('\\').next() == Some("Routes"))
    {
        if let Some(array) = node
            .child_by_field_name("arguments")
            .and_then(|n| children(n).next())
            .and_then(|n| children(n).last())
        {
            yaml(&config_value(array, source), root, dir, loads);
        }
        return;
    }
    if node.kind() == "member_call_expression" && name(node) == Some("import") {
        let resource = arg(node, 0);
        if matches!(arg(node, 1), Some("attribute" | "annotation"))
            || resource.is_some_and(|r| r == "routing.controllers" || r.ends_with('/'))
        {
            let mut prefix = Some("");
            let mut excluded = false;
            let mut parent = node.parent();
            while let Some(call) = parent.filter(|p| p.kind() == "member_call_expression") {
                match name(call) {
                    Some("prefix") => prefix = arg(call, 0),
                    Some("exclude") => excluded = true,
                    _ => {}
                }
                parent = call.parent();
            }
            add(root, dir, resource, prefix, excluded, loads);
        }
    }
    for child in children(node) {
        php(child, source, root, dir, loads);
    }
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
            if load.prefix.is_none() {
                let message = "Symfony route loader prefix may be missing. Use a literal directory and prefix.";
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

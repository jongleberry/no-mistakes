use super::syntax;
use crate::codebase::ts_resolver::normalize_path;
use std::collections::BTreeSet;
use std::path::Path;

pub(crate) struct RustProjection(pub(super) syntax::Parsed);

pub(crate) fn ordinary_links(
    sources: &crate::codebase::ts_source::SourceStore,
    file: &syn::File,
    module: Option<&str>,
    source: &Path,
    package: Option<&Path>,
    module_name: impl Fn(&Path) -> Option<String>,
) -> (Vec<String>, Vec<String>) {
    let parsed = syntax::project(file);
    let mut imports = BTreeSet::new();
    for path in parsed
        .paths
        .iter()
        .chain(parsed.inline.iter().flat_map(|i| &i.paths))
    {
        if path.absolute || path.segments.is_empty() {
            continue;
        }
        let mut parts: Vec<_> = module
            .into_iter()
            .flat_map(|m| m.split('.'))
            .chain(path.scope.iter().map(String::as_str))
            .collect();
        let mut rest = path.segments.as_slice();
        match rest[0].as_str() {
            "crate" => {
                parts.clear();
                rest = &rest[1..];
            }
            "self" => rest = &rest[1..],
            "super" => {
                while rest.first().is_some_and(|s| s == "super") {
                    parts.pop();
                    rest = &rest[1..];
                }
            }
            _ => continue,
        }
        parts.extend(rest.iter().map(String::as_str));
        if path.import != Some(true) {
            parts.pop();
        }
        while !parts.is_empty() {
            imports.insert(parts.join("."));
            parts.pop();
        }
    }
    let parent = source.parent().unwrap_or(source);
    let mut mods = BTreeSet::new();
    for child in &parsed.modules {
        if let Some(path) = &child.path {
            let target = normalize_path(&parent.join(&child.directory).join(path));
            mods.extend(module_name(&target));
        } else {
            let mut parts = child.scope.clone();
            parts.push(child.name.clone());
            mods.insert(parts.join("."));
        }
    }
    for include in &parsed.includes {
        let base = if include.manifest_relative {
            package
        } else {
            Some(parent)
        };
        if let Some(base) = base {
            let target = normalize_path(&base.join(&include.path));
            if target.extension().is_some_and(|ext| ext == "rs") {
                mods.extend(module_name(&target));
            }
        }
    }
    sources.save_rust_projection(source, Some(RustProjection(parsed)));
    (imports.into_iter().collect(), mods.into_iter().collect())
}

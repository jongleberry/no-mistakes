use super::syntax;
use crate::codebase::ts_resolver::normalize_path;
use std::collections::BTreeSet;
use std::path::Path;

pub(crate) struct RustProjection(pub(super) syntax::Parsed);

pub(crate) struct OrdinaryRustLinks {
    pub(crate) local_items: BTreeSet<(String, String)>,
    pub(crate) imports: Vec<String>,
    pub(crate) mods: Vec<String>,
    pub(crate) external_paths: ExternalPaths,
}

pub(crate) fn ordinary_links(
    file: &syn::File,
    module: Option<&str>,
    source: &Path,
    package: Option<&Path>,
    module_name: impl Fn(&Path) -> Option<String>,
) -> OrdinaryRustLinks {
    let parsed = syntax::project(file);
    let mut imports = BTreeSet::new();
    let mut local_items = BTreeSet::new();
    let mut external_paths = BTreeSet::new();
    for path in parsed
        .paths
        .iter()
        .chain(parsed.inline.iter().flat_map(|i| &i.paths))
    {
        if path.segments.is_empty() {
            continue;
        }
        if !path.absolute && matches!(path.segments[0].as_str(), "crate" | "self" | "super") {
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
                _ => unreachable!(),
            }
            parts.extend(rest.iter().map(String::as_str));
            // Keep the leaf paired with its module before reducing paths to file edges.
            if let [parents @ .., name] = parts.as_slice() {
                if !parents.is_empty() {
                    local_items.insert((parents.join("."), (*name).to_owned()));
                }
            }
            if path.import != Some(true) {
                parts.pop();
            }
            while !parts.is_empty() {
                imports.insert(parts.join("."));
                parts.pop();
            }
            continue;
        }
        let (expanded, is_abs) = expand_external_binding(path, &parsed.bindings);
        if expanded.is_empty()
            || (!is_abs && matches!(expanded[0].as_str(), "crate" | "self" | "super"))
        {
            continue;
        }
        if expanded.len() >= 2 || path.import == Some(true) || is_abs {
            external_paths.insert((expanded, path.import == Some(true)));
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
    let mut includes = Vec::new();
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
            includes.push(target);
        }
    }
    OrdinaryRustLinks {
        local_items,
        imports: imports.into_iter().collect(),
        mods: mods.into_iter().collect(),
        external_paths: ExternalPaths {
            paths: external_paths.into_iter().collect(),
            includes,
            projection: Some(RustProjection(parsed)),
            unparsed: None,
        },
    }
}

fn expand_external_binding(
    path: &syntax::ScopedPath,
    bindings: &[syntax::Binding],
) -> (Vec<String>, bool) {
    let mut segments = path.segments.clone();
    let mut is_abs = path.absolute;
    if is_abs {
        return (segments, true);
    }
    for _ in 0..4 {
        let Some(head) = segments.first() else {
            break;
        };
        if matches!(head.as_str(), "crate" | "self" | "super") {
            break;
        }
        let Some(binding) = bindings.iter().find(|b| {
            b.name == *head
                && b.path.block.is_none()
                && (b.path.scope.is_empty() || b.path.scope == path.scope)
                && !b.path.segments.is_empty()
                && b.path.segments.first().map(String::as_str) != Some(head.as_str())
        }) else {
            break;
        };
        let mut next = binding.path.segments.clone();
        next.extend_from_slice(&segments[1..]);
        segments = next;
        is_abs |= binding.path.absolute;
    }
    (segments, is_abs)
}

#[derive(Default)]
pub(crate) struct ExternalPaths {
    pub(crate) paths: Vec<(Vec<String>, bool)>,
    includes: Vec<std::path::PathBuf>,
    projection: Option<RustProjection>,
    unparsed: Option<borrowed::Unparsed>,
}

impl ExternalPaths {
    /// Hand the projection to Cargo ownership, which must not parse again.
    pub(crate) fn into_projection(self) -> Option<RustProjection> {
        self.projection
    }

    /// Whether the file's paths come from its syntax tree.
    pub(crate) fn is_parsed(&self) -> bool {
        self.projection.is_some()
    }

    /// Top-level `use` bindings, keeping the first binding for each name.
    pub(crate) fn top_bindings(&self) -> Option<crate::fx::FxHashMap<&str, &[String]>> {
        let mut map = crate::fx::fx_map();
        for binding in &self.parsed()?.bindings {
            if binding.path.block.is_none()
                && binding.path.scope.is_empty()
                && !binding.path.segments.is_empty()
                && binding.path.segments[0] != binding.name
            {
                map.entry(binding.name.as_str())
                    .or_insert(binding.path.segments.as_slice());
            }
        }
        Some(map)
    }

    fn parsed(&self) -> Option<&syntax::Parsed> {
        self.projection.as_ref().map(|projection| &projection.0)
    }
}

mod borrowed;
mod names;
mod resolve;
mod targets;
pub(crate) use borrowed::{borrowed_files, Borrowed, UnreadInclude};
pub(crate) use resolve::{resolve_names, LostNames};
pub(crate) use targets::target_files;

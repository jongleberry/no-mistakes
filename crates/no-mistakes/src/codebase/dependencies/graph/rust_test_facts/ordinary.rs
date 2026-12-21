use super::syntax;
use crate::codebase::ts_resolver::normalize_path;
use std::collections::BTreeSet;
use std::path::Path;

pub(crate) struct RustProjection(pub(super) syntax::Parsed);

pub(crate) struct OrdinaryRustLinks {
    pub(crate) imports: Vec<String>,
    pub(crate) mods: Vec<String>,
    pub(crate) external_paths: ExternalPaths,
}

pub(crate) fn ordinary_links(
    sources: &crate::codebase::ts_source::SourceStore,
    file: &syn::File,
    module: Option<&str>,
    source: &Path,
    package: Option<&Path>,
    module_name: impl Fn(&Path) -> Option<String>,
) -> OrdinaryRustLinks {
    let parsed = syntax::project(file);
    let mut imports = BTreeSet::new();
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
    let modules = Some(parsed.modules.clone());
    sources.save_rust_projection(source, Some(RustProjection(parsed)));
    OrdinaryRustLinks {
        imports: imports.into_iter().collect(),
        mods: mods.into_iter().collect(),
        external_paths: ExternalPaths {
            paths: external_paths.into_iter().collect(),
            modules,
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
    modules: Option<Vec<syntax::Module>>,
}

pub(crate) fn target_files(
    workspace: &super::OrdinaryWorkspace,
    files: &[(std::path::PathBuf, ExternalPaths)],
    unread: &mut BTreeSet<std::path::PathBuf>,
) -> (crate::fx::PathSet, crate::fx::PathSet) {
    use crate::fx::{FxHashMap, FxHashSet, PathSet};
    let inventory: PathSet = files.iter().map(|(path, _)| path.clone()).collect();
    let declarations: FxHashMap<_, _> = files
        .iter()
        .map(|(path, links)| (path.as_path(), &links.modules))
        .collect();
    let mut builds = PathSet::default();
    let mut ordinary = PathSet::default();
    let mut visited = FxHashSet::default();
    let mut pending: Vec<_> = workspace
        .packages
        .values()
        .filter_map(|pkg| pkg.build_script.as_deref())
        .map(|path| (path, true, true))
        .collect();
    if pending.is_empty() {
        return (builds, ordinary);
    }
    let roots = workspace.target_roots.iter();
    pending.extend(roots.map(|path| (path.as_path(), true, false)));
    while let Some((file, directory_owned, build)) = pending.pop() {
        if !visited.insert((file, directory_owned, build)) {
            continue;
        }
        let reached = if build { &mut builds } else { &mut ordinary };
        reached.insert(file.to_owned());
        let Some(Some(modules)) = declarations.get(file) else {
            if build {
                unread.insert(file.to_owned());
            }
            continue;
        };
        for module in modules {
            if let Some(child) =
                super::modules::declared_file(file, module, &inventory, directory_owned)
            {
                if workspace.owner_dir(child) == workspace.owner_dir(file) {
                    pending.push((child, module.path.is_some(), build));
                }
            }
        }
    }
    (builds, ordinary)
}

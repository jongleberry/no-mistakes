use super::super::facts::{owning_package, rust_module_from_path, LangFactMap};
use crate::codebase::dependencies::graph::rust_test_facts::{
    borrowed_files, resolve_names, target_files, ExternalPaths, OrdinaryWorkspace,
};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub(super) struct FileLocation {
    pub(super) package: Option<String>,
    pub(super) package_root: Option<PathBuf>,
    pub(super) src_root: Option<PathBuf>,
    pub(super) module: Option<String>,
}

pub(super) fn resolve_file_location(
    root: &Path,
    path: &Path,
    roots: &[PathBuf],
    packages: &[String],
    workspace: &OrdinaryWorkspace,
) -> FileLocation {
    let owner_dir = workspace.owner_dir(path);
    let owner_pkg = owner_dir.and_then(|dir| workspace.packages.get(dir));
    let package = owner_pkg
        .map(|pkg| pkg.name.clone())
        .or_else(|| owning_package(path, roots, packages));
    let package_root = owner_dir.map(Path::to_path_buf).or_else(|| {
        package.as_ref().map(|name| {
            crate::codebase::ts_resolver::normalize_path(&crate::config::resolve(
                root,
                Path::new(name),
            ))
        })
    });
    let is_custom_lib = owner_pkg.and_then(|p| p.library.as_deref()) == Some(path);
    let src_root = owner_pkg
        .and_then(|p| p.library.as_deref()?.parent().map(Path::to_path_buf))
        .or_else(|| {
            package_root.as_ref().map(|pkg| {
                let src = pkg.join("src");
                if src.is_dir() {
                    src
                } else {
                    pkg.clone()
                }
            })
        });
    let module = if is_custom_lib {
        None
    } else {
        src_root
            .as_ref()
            .and_then(|pkg| rust_module_from_path(pkg, path))
    };
    FileLocation {
        package,
        package_root,
        src_root,
        module,
    }
}

/// The names written after `::` on a path that starts in a dependency.
fn dependency_names(
    paths: &BTreeSet<String>,
    external: &ExternalPaths,
    is_dependency: impl Fn(&str) -> bool,
) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for path in paths {
        let segments: Vec<String> = path.split('.').map(str::to_string).collect();
        if external
            .root_of(&segments)
            .is_some_and(|head| is_dependency(&head))
        {
            names.extend(segments.into_iter().skip(1));
        }
    }
    names
}

pub(super) fn apply_workspace_facts(
    workspace: &OrdinaryWorkspace,
    external_by_file: &[(PathBuf, ExternalPaths)],
    unlisted: &[(PathBuf, ExternalPaths)],
    facts: &mut LangFactMap,
) {
    for pkg in workspace.packages.values() {
        if let Some(lib) = &pkg.library {
            facts.package_roots.insert(pkg.name.clone(), lib.clone());
        }
        if let Some(reachable) = &pkg.reachable {
            let names = reachable
                .iter()
                .filter_map(|dir| workspace.packages.get(dir));
            let names = names.map(|target| target.name.clone()).collect();
            facts.crate_reach.insert(pkg.name.clone(), names);
        }
        for target_dir in &pkg.dep_packages {
            if let Some(target_pkg) = workspace.packages.get(target_dir) {
                if target_pkg.name != pkg.name {
                    facts
                        .package_path_deps
                        .insert((pkg.name.clone(), target_pkg.name.clone()));
                }
            }
        }
    }
    let borrowed = borrowed_files(workspace, external_by_file, unlisted);
    facts.unbound_files.extend(borrowed);
    let (builds, ordinary) = target_files(workspace, external_by_file, &mut facts.unread_files);
    for (file_path, external_paths) in external_by_file {
        let owner = workspace
            .owner_dir(file_path)
            .and_then(|dir| Some((dir, workspace.packages.get(dir)?)));
        if owner.is_none() || !external_paths.is_parsed() {
            facts.unbound_files.insert(file_path.clone());
        }
        let Some((owner_dir, pkg)) = owner else {
            continue;
        };
        let mut resolved = BTreeSet::new();
        let contexts: &[bool] = match (builds.contains(file_path), ordinary.contains(file_path)) {
            (true, true) => &[true, false],
            (true, false) => &[true],
            (false, _) => &[false],
        };
        for &is_build in contexts {
            let aliases = if is_build {
                &pkg.build_dep_aliases
            } else {
                &pkg.dep_aliases
            };
            for (segments, is_import) in &external_paths.paths {
                let Some(head) = segments.first() else {
                    continue;
                };
                let target_dir = aliases.get(head).map(PathBuf::as_path).or_else(|| {
                    (!is_build
                        && head == &pkg.library_name
                        && pkg
                            .library
                            .as_deref()
                            .is_some_and(|lib| lib != file_path.as_path()))
                    .then_some(owner_dir)
                });
                let Some(target_pkg) = target_dir.and_then(|dir| workspace.packages.get(dir))
                else {
                    continue;
                };
                let rest = &segments[1..];
                let mut parts: Vec<&str> = rest.iter().map(String::as_str).collect();
                if !*is_import && !parts.is_empty() {
                    parts.pop();
                }
                let mut matched = false;
                while !parts.is_empty() {
                    if let Some(cands) = facts.files_by_module.get(&parts.join(".")) {
                        let hits: Vec<_> = cands
                            .iter()
                            .filter(|p| {
                                facts.files.get(*p).and_then(|f| f.package.as_deref())
                                    == Some(target_pkg.name.as_str())
                            })
                            .cloned()
                            .collect();
                        if !hits.is_empty() {
                            resolved.extend(hits);
                            matched = true;
                            break;
                        }
                    }
                    parts.pop();
                }
                if !matched {
                    if let Some(lib) = &target_pkg.library {
                        resolved.insert(lib.clone());
                    }
                }
            }
        }
        if let Some(file) = facts.files.get_mut(file_path) {
            file.resolved_imports = resolved.into_iter().collect();
        }
        if let Some(members) = facts.rust_members.get_mut(file_path) {
            members.dependency_names = dependency_names(&members.paths, external_paths, |head| {
                pkg.dep_aliases.contains_key(head) || pkg.build_dep_aliases.contains_key(head)
            });
        }
    }
    let named = crate::perf_trace::trace("rust.resolve_names", || {
        resolve_names(workspace, external_by_file)
    });
    for (file_path, mut targets) in named {
        if let Some(file) = facts.files.get_mut(&file_path) {
            targets.retain(|target| file.resolved_imports.binary_search(target).is_err());
            file.named_imports = targets;
        }
    }
}

use super::super::compile_patterns;
use super::{BuildInputs, Operation};
use crate::codebase::dotnet::msbuild_paths::{
    has_msbuild_expression, resolve_msbuild_dir_expression,
};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

impl BuildInputs {
    // Replay the same ordered operations for the live inventory and missing change roots.
    pub(in crate::codebase::dotnet) fn files(
        &self,
        directory: &Path,
        inventory: &[PathBuf],
    ) -> BTreeSet<PathBuf> {
        let mut members: BTreeMap<&str, BTreeSet<PathBuf>> = BTreeMap::new();
        for operation in &self.operations {
            match operation {
                Operation::Defaults {
                    app_page,
                    application,
                    pages,
                    maui,
                    exclude,
                } => {
                    let excluded = split_static_paths(directory, inventory, Some(exclude));
                    let app = directory.join("App.xaml");
                    for file in split_static_paths(directory, inventory, Some("**/*.xaml")) {
                        if excluded.contains(&file) {
                            continue;
                        }
                        if *maui {
                            members.entry("mauixaml").or_default().insert(file.clone());
                        }
                        if *application && file == app {
                            members
                                .entry("applicationdefinition")
                                .or_default()
                                .insert(file);
                        } else if *pages && (file != app || *app_page) {
                            members.entry("page").or_default().insert(file);
                        }
                    }
                }
                Operation::Item {
                    kind,
                    base,
                    include,
                    exclude,
                    remove,
                } => {
                    let paths = |list: &Option<String>, widen| {
                        split_inputs(directory, base, inventory, list.as_deref(), widen)
                    };
                    let excluded = paths(exclude, false);
                    let files = members.entry(kind).or_default();
                    files.extend(
                        paths(include, true)
                            .into_iter()
                            .filter(|p| !excluded.contains(p)),
                    );
                    for path in paths(remove, false) {
                        files.remove(&path);
                    }
                }
            }
        }
        members.into_values().flatten().collect()
    }
}

fn split_static_paths(directory: &Path, inventory: &[PathBuf], list: Option<&str>) -> Vec<PathBuf> {
    list.into_iter()
        .flat_map(|list| list.split(';'))
        .map(str::trim)
        .filter(|value| !value.is_empty() && !has_msbuild_expression(value))
        .flat_map(|value| compile_patterns::expand(directory, value, inventory))
        .collect()
}

fn split_inputs(
    directory: &Path,
    base: &Path,
    inventory: &[PathBuf],
    list: Option<&str>,
    widen: bool,
) -> Vec<PathBuf> {
    list.into_iter()
        .flat_map(|list| list.split(';'))
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .flat_map(|value| {
            if !has_msbuild_expression(value) {
                compile_patterns::expand(directory, value, inventory)
            } else if let Some(path) = resolve_msbuild_dir_expression(base, Some(directory), value)
            {
                compile_patterns::expand_path(path, inventory)
            } else if widen {
                inventory
                    .iter()
                    .filter(|file| file.starts_with(directory))
                    .filter(|file| {
                        !file
                            .strip_prefix(directory)
                            .expect("project descendant should have a relative path")
                            .components()
                            .any(|component| {
                                component.as_os_str() == OsStr::new("bin")
                                    || component.as_os_str() == OsStr::new("obj")
                            })
                    })
                    .cloned()
                    .collect()
            } else {
                Vec::new()
            }
        })
        .collect()
}

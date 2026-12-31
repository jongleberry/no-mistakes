use super::{compile_patterns, Items, Node, Path, PathBuf};
use crate::codebase::dotnet::msbuild_paths::{
    has_msbuild_expression, resolve_msbuild_dir_expression,
};
use crate::codebase::dotnet::project_items::BUILD_INPUT_KINDS;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;

#[derive(Default)]
pub(in crate::codebase::dotnet::project_static) struct BuildInputs {
    members: BTreeMap<String, BTreeSet<PathBuf>>,
    switches: BTreeSet<&'static str>,
}

impl BuildInputs {
    pub(super) fn note_switch(&mut self, name: &str) {
        if let Some(key) = ["usewpf", "usewinui", "usemaui"]
            .into_iter()
            .find(|key| name.eq_ignore_ascii_case(key))
        {
            self.switches.insert(key);
        }
    }

    pub(in crate::codebase::dotnet::project_static) fn files(self) -> BTreeSet<PathBuf> {
        self.members.into_values().flatten().collect()
    }
}

pub(super) fn is_build_input(name: &str) -> bool {
    BUILD_INPUT_KINDS
        .iter()
        .any(|kind| name.eq_ignore_ascii_case(kind))
}

impl Items<'_> {
    pub(super) fn add_build_input_defaults(&mut self) {
        if self.metadata.resources.copies_only || !self.metadata.resources.sdk {
            return;
        }
        let windows_xaml = ["usewpf", "usewinui"]
            .iter()
            .any(|key| self.possibly_enabled(key));
        let maui = self.possibly_enabled("usemaui");
        if self.property_false("enabledefaultitems") {
            return;
        }
        let application =
            windows_xaml && !self.property_false("enabledefaultapplicationdefinition");
        let windows_xaml_inputs = windows_xaml && !self.property_false("enabledefaultpageitems");
        let maui_inputs = maui
            && !self.property_false("enabledefaultmauiitems")
            && !self.property_false("enabledefaultxamlitems");
        if !application && !windows_xaml_inputs && !maui_inputs {
            return;
        }
        let exclude_patterns = self
            .properties
            .get("defaultitemexcludes")
            .map(String::as_str)
            .unwrap_or_default();
        let excluded_files = split_static_paths(
            self.directory,
            self.inventory,
            Some(&format!("bin/**;obj/**;{exclude_patterns}")),
        );
        for file in split_static_paths(self.directory, self.inventory, Some("**/*.xaml")) {
            if excluded_files.contains(&file) {
                continue;
            }
            let inputs = &mut self.metadata.build_inputs.members;
            if maui_inputs {
                inputs
                    .entry("mauixaml".into())
                    .or_default()
                    .insert(file.clone());
            }
            if file
                .strip_prefix(self.directory)
                .is_ok_and(|path| path == Path::new("App.xaml"))
            {
                if application {
                    inputs
                        .entry("applicationdefinition".into())
                        .or_default()
                        .insert(file);
                }
            } else if windows_xaml_inputs {
                inputs.entry("page".into()).or_default().insert(file);
            }
        }
    }

    pub(super) fn build_input(&mut self, item: Node<'_, '_>, base: &Path, uncertainty: u8) {
        let paths = |name| {
            let list = super::properties::attribute_list(item, name, &self.properties);
            split_inputs(
                self.directory,
                base,
                self.inventory,
                list.as_deref(),
                name == "Include",
            )
        };
        let excluded_files = paths("Exclude");
        let members = self
            .metadata
            .build_inputs
            .members
            .entry(item.tag_name().name().to_ascii_lowercase())
            .or_default();
        for path in paths("Include") {
            if !excluded_files.contains(&path) {
                members.insert(path);
            }
        }
        if uncertainty == 0 {
            for path in paths("Remove") {
                members.remove(&path);
            }
        }
    }

    fn possibly_enabled(&self, key: &str) -> bool {
        // Conditional or unresolved assignments disappear from the static property map.
        self.metadata.build_inputs.switches.contains(key) && !self.property_false(key)
    }

    fn property_false(&self, key: &str) -> bool {
        self.properties
            .get(key)
            .is_some_and(|value| value.trim().eq_ignore_ascii_case("false"))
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

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "build_inputs_tests.rs"]
mod tests;

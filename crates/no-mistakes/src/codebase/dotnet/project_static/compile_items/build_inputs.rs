use super::{compile_patterns, Items, Node, Path, PathBuf};
use crate::codebase::dotnet::msbuild_paths::has_msbuild_expression;
use crate::codebase::dotnet::project_items::BUILD_INPUT_KINDS;
use std::ffi::OsStr;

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
            .any(|key| self.property_true(key));
        let maui = self.property_true("usemaui");
        if self.property_false("enabledefaultitems") {
            return;
        }
        let windows_xaml_inputs = windows_xaml && !self.property_false("enabledefaultpageitems");
        let maui_inputs = maui
            && !self.property_false("enabledefaultmauiitems")
            && !self.property_false("enabledefaultxamlitems");
        if !windows_xaml_inputs && !maui_inputs {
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
            if !excluded_files.contains(&file) {
                self.metadata.build_inputs.insert(file);
            }
        }
    }

    pub(super) fn build_input(&mut self, item: Node<'_, '_>, uncertainty: u8) {
        let include = super::properties::attribute_list(item, "Include", &self.properties);
        let exclude_list = super::properties::attribute_list(item, "Exclude", &self.properties);
        let remove = super::properties::attribute_list(item, "Remove", &self.properties);
        let excluded_files =
            split_static_paths(self.directory, self.inventory, exclude_list.as_deref());
        for path in split_inputs(self.directory, self.inventory, include.as_deref()) {
            if !excluded_files.contains(&path) {
                self.metadata.build_inputs.insert(path);
            }
        }
        if uncertainty == 0 {
            for path in split_static_paths(self.directory, self.inventory, remove.as_deref()) {
                self.metadata.build_inputs.remove(&path);
            }
        }
    }

    fn property_true(&self, key: &str) -> bool {
        self.properties
            .get(key)
            .is_some_and(|value| value.trim().eq_ignore_ascii_case("true"))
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

fn split_inputs(directory: &Path, inventory: &[PathBuf], list: Option<&str>) -> Vec<PathBuf> {
    list.into_iter()
        .flat_map(|list| list.split(';'))
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .flat_map(|value| {
            if has_msbuild_expression(value) {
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
                compile_patterns::expand(directory, value, inventory)
            }
        })
        .collect()
}

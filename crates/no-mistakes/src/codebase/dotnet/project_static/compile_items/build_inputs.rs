use super::{Items, Node, Path, PathBuf};
use crate::codebase::dotnet::project_items::BUILD_INPUT_KINDS;
use std::collections::BTreeSet;

mod evaluation;
mod runtime;

#[derive(Debug, Clone, Default)]
pub(crate) struct BuildInputs {
    runtime: runtime::References,
    operations: Vec<Operation>,
    switches: BTreeSet<&'static str>,
}

#[derive(Debug, Clone)]
enum Operation {
    Defaults {
        app_page: bool,
        application: bool,
        pages: bool,
        maui: bool,
        exclude: String,
    },
    Item {
        kind: String,
        base: PathBuf,
        include: Option<String>,
        exclude: Option<String>,
        remove: Option<String>,
    },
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
}

pub(super) fn is_build_input(name: &str) -> bool {
    BUILD_INPUT_KINDS
        .iter()
        .any(|kind| name.eq_ignore_ascii_case(kind))
}

impl Items<'_> {
    pub(super) fn add_build_input_defaults(&mut self) {
        if !self.metadata.resources.sdk {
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
        self.metadata
            .build_inputs
            .operations
            .push(Operation::Defaults {
                app_page: self.possibly_enabled("usewpf"),
                application,
                pages: windows_xaml_inputs,
                maui: maui_inputs,
                exclude: format!("bin/**;obj/**;{exclude_patterns}"),
            });
    }

    pub(super) fn build_input(&mut self, item: Node<'_, '_>, base: &Path, uncertainty: u8) {
        let list = |name| super::properties::attribute_list(item, name, &self.properties);
        self.metadata.build_inputs.operations.push(Operation::Item {
            kind: item.tag_name().name().to_ascii_lowercase(),
            base: base.to_owned(),
            include: list("Include"),
            exclude: list("Exclude"),
            remove: if uncertainty == 0 {
                list("Remove")
            } else {
                None
            },
        });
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

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "build_inputs_tests.rs"]
mod tests;

use super::scope::sdk_path;
use super::{attribute, Items};
use roxmltree::Node;
use std::path::Path;

impl Items<'_> {
    pub(super) fn setting(&mut self, item: Node<'_, '_>, uncertain: bool) {
        let name = item.tag_name().name();
        let switch = if name.eq_ignore_ascii_case("ImportDirectoryBuildProps") {
            &mut self.props
        } else if name.eq_ignore_ascii_case("ImportDirectoryBuildTargets") {
            &mut self.targets
        } else {
            return;
        };
        let value = item
            .text()
            .and_then(|text| text.trim().to_ascii_lowercase().parse().ok());
        *switch = value.filter(|_| !uncertain || *switch == value);
    }

    pub(super) fn import_item(&mut self, item: Node<'_, '_>, base: &Path, uncertain: bool) {
        if let Some(value) = attribute(item, "Project") {
            let sdk = attribute(item, "Sdk").map(|_| sdk_path(value));
            if sdk.as_deref() == Some("sdk.props") {
                self.sdk_props(uncertain);
            } else if sdk.as_deref() == Some("sdk.targets") {
                self.inherited("Directory.Build.targets", self.targets, uncertain);
            } else {
                self.import(super::super::resolve_msbuild_path(base, value), uncertain);
            }
        }
    }
}

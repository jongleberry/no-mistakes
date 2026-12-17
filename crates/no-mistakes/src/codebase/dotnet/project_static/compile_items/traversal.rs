use super::scope::sdk_path;
use super::{attribute, Items, Visit, POSITIONAL};
use crate::codebase::ts_source::SourceStore;
use roxmltree::{Document, Node};
use std::path::{Path, PathBuf};

impl Items<'_> {
    pub(super) fn import(&mut self, path: PathBuf, uncertainty: u8) {
        if !self.inventory.contains(&path)
            || (self.seen.len() >= 64 && !self.seen.contains_key(&path))
        {
            self.fallback();
            return;
        }
        let mut uncertainty = uncertainty;
        if let Some(previous) = self.seen.get(&path) {
            let upgrading = (previous.uncertainty & !POSITIONAL) != 0
                && (uncertainty == 0 || uncertainty == POSITIONAL);
            if !upgrading {
                return;
            }
            let unchanged = self.compile_operations == previous.compile_operations
                && self.setting_operations == previous.setting_operations;
            uncertainty = if unchanged { uncertainty } else { POSITIONAL };
        }
        self.seen.insert(
            path.clone(),
            Visit {
                uncertainty,
                compile_operations: self.compile_operations,
                setting_operations: self.setting_operations,
            },
        );
        let Some(xml) = SourceStore::read_optional(self.sources, &path) else {
            self.fallback();
            return;
        };
        let recovered;
        let mut incomplete = false;
        let document = match Document::parse(xml.as_ref()) {
            Ok(document) => Some(document),
            Err(error) => {
                incomplete = true;
                self.metadata.error.get_or_insert(error.to_string());
                self.fallback();
                recovered = super::recovery::prefix(xml.as_ref(), error.pos());
                Document::parse(&recovered).ok()
            }
        };
        if let Some(document) = document {
            self.document(
                &document,
                path.parent().unwrap_or(self.directory),
                uncertainty | if incomplete { super::RECOVERED } else { 0 },
            );
        }
        if let Some(visit) = self.seen.get_mut(&path) {
            visit.compile_operations = self.compile_operations;
            visit.setting_operations = self.setting_operations;
        }
    }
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

    pub(super) fn import_item(&mut self, item: Node<'_, '_>, base: &Path, uncertainty: u8) {
        if let Some(value) = attribute(item, "Project") {
            let sdk = attribute(item, "Sdk").map(|_| sdk_path(value));
            if sdk.as_deref() == Some("sdk.props") {
                self.sdk_props(uncertainty);
            } else if sdk.as_deref() == Some("sdk.targets") {
                self.inherited("Directory.Build.targets", self.targets, uncertainty);
            } else {
                self.import(super::super::resolve_msbuild_path(base, value), uncertainty);
            }
        }
    }
}

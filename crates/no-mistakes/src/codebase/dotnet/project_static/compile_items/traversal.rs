use super::{Items, Phase, Visit, IMPORT_VISIT_CAP, POSITIONAL};
use crate::codebase::ts_source::SourceStore;
use roxmltree::{Document, Node};
use std::path::{Path, PathBuf};

impl Items<'_> {
    pub(super) fn note_skipped_import(&mut self, path: &Path, reason: &str, phase: Phase) {
        let relative = path.strip_prefix(self.directory).unwrap_or(path);
        let label = no_mistakes_invocation::RepoPath::slash_os_display(relative);
        let fresh = self
            .metadata
            .skipped_imports
            .insert(format!("Skipped MSBuild import `{label}` because {reason}"));
        // The unread file could have replaced values recorded before it.
        // Widening waits until the item pass reaches this import. Switches
        // must change before the property pass records the next SDK import.
        if fresh {
            self.properties.clear();
        }
        if phase == Phase::Properties {
            self.properties.clear();
            self.props = None;
            self.targets = None;
            self.packages = None;
            self.manage_central_versions = None;
            self.invalidate_directory_build_paths();
        }
        if phase == Phase::Items {
            self.fallback();
        }
    }

    pub(super) fn walk(
        &mut self,
        document: &Document<'_>,
        current: &Path,
        base: &Path,
        uncertainty: u8,
        phase: Phase,
    ) {
        for item in document.descendants().filter(Node::is_element) {
            let scope = super::scope::classify_scope(item);
            if scope == super::scope::Scope::Disabled {
                continue;
            }
            let name = item.tag_name().name();
            let item_uncertainty = uncertainty
                | if scope == super::scope::Scope::Uncertain {
                    super::CONDITIONAL
                } else {
                    0
                };
            if name.eq_ignore_ascii_case("Import") {
                self.resolve_import_target(item, current, base, item_uncertainty, phase);
            } else if phase == Phase::Properties
                && !super::scope::inside_target(item)
                && item.parent_element().is_some_and(|parent| {
                    parent
                        .tag_name()
                        .name()
                        .eq_ignore_ascii_case("PropertyGroup")
                })
            {
                self.setting_operations += 1;
                self.setting(item, base, item_uncertainty != 0);
            } else if phase == Phase::Items
                && item.parent_element().is_some_and(|parent| {
                    parent.tag_name().name().eq_ignore_ascii_case("ItemGroup")
                })
            {
                if name.eq_ignore_ascii_case("Compile") {
                    self.item_operations += 1;
                    self.compile(item, item_uncertainty);
                } else if name.eq_ignore_ascii_case("PackageReference") {
                    self.item_operations += 1;
                    self.package_reference(item, item_uncertainty);
                } else if name.eq_ignore_ascii_case("GlobalPackageReference") {
                    self.item_operations += 1;
                    self.global_package_reference(item, item_uncertainty);
                } else if name.eq_ignore_ascii_case("ProjectReference") {
                    self.item_operations += 1;
                    self.project_reference(item, base, item_uncertainty);
                }
            }
        }
    }

    pub(super) fn import(&mut self, path: PathBuf, uncertainty: u8, phase: Phase) {
        if !self.inventory_set.contains(path.as_path()) {
            self.note_skipped_import(&path, "it is missing from the file inventory", phase);
            return;
        }
        if self.seen.len() >= IMPORT_VISIT_CAP && !self.seen.contains_key(&path) {
            let reason = format!("the {IMPORT_VISIT_CAP}-file import visit cap was reached");
            self.note_skipped_import(&path, &reason, phase);
            return;
        }
        let mut uncertainty = uncertainty;
        let continuing_items = self
            .seen
            .get(&path)
            .is_some_and(|previous| phase == Phase::Items && !previous.items_applied);
        if !continuing_items {
            if let Some(previous) = self.seen.get(&path) {
                let upgrading = (previous.uncertainty & !POSITIONAL) != 0
                    && (uncertainty == 0 || uncertainty == POSITIONAL);
                if !upgrading {
                    return;
                }
                let unchanged = self.item_operations == previous.item_operations
                    && self.setting_operations == previous.setting_operations;
                uncertainty = if unchanged { uncertainty } else { POSITIONAL };
            }
        }
        // Mark items before descending so a cycle cannot re-enter this file.
        let items_applied = phase == Phase::Items
            || self
                .seen
                .get(&path)
                .is_some_and(|previous| previous.items_applied);
        self.seen.insert(
            path.clone(),
            Visit {
                uncertainty,
                item_operations: self.item_operations,
                setting_operations: self.setting_operations,
                items_applied,
            },
        );
        let xml = match SourceStore::read_any_encoding(self.sources, &path) {
            Ok(xml) => xml,
            Err(error) => {
                let reason = format!("it could not be read: {error}");
                self.note_skipped_import(&path, &reason, phase);
                return;
            }
        };
        let mut recovered = String::new();
        let (document, error) = super::recovery::parse_project_xml(xml.as_ref(), &mut recovered);
        let incomplete = error.is_some();
        if let Some(error) = error {
            self.metadata
                .import_errors
                .entry(path.clone())
                .or_insert(error);
            self.fallback();
        }
        if let Some(document) = document {
            self.walk(
                &document,
                &path,
                path.parent().unwrap_or(self.directory),
                uncertainty | if incomplete { super::RECOVERED } else { 0 },
                phase,
            );
        }
        if let Some(visit) = self.seen.get_mut(&path) {
            visit.item_operations = self.item_operations;
            visit.setting_operations = self.setting_operations;
            if phase == Phase::Items {
                visit.items_applied = true;
            }
        }
    }

    pub(super) fn setting(&mut self, item: Node<'_, '_>, base: &Path, uncertain: bool) {
        super::properties::record(&mut self.properties, item, uncertain);
        let name = item.tag_name().name();
        let text = item.text().unwrap_or("");
        if super::directory_build::try_record_override(
            name,
            (&mut self.props_path, &mut self.targets_path),
            text,
            (base, self.directory),
            &self.properties,
            uncertain,
        ) {
            return;
        }
        let switch = if name.eq_ignore_ascii_case("ImportDirectoryBuildProps") {
            &mut self.props
        } else if name.eq_ignore_ascii_case("ImportDirectoryBuildTargets") {
            &mut self.targets
        } else if name.eq_ignore_ascii_case("ImportDirectoryPackagesProps") {
            &mut self.packages
        } else if name.eq_ignore_ascii_case("ManagePackageVersionsCentrally") {
            &mut self.manage_central_versions
        } else {
            return;
        };
        let value = item
            .text()
            .and_then(|text| text.trim().to_ascii_lowercase().parse().ok());
        *switch = value.filter(|_| !uncertain || *switch == value);
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "traversal_tests.rs"]
mod tests;

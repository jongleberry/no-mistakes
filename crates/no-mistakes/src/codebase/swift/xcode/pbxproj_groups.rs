use super::types::SwiftXcodeDiagnostic;
use crate::codebase::ts_resolver::normalize_path;
use apple_plist::{Dictionary, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(super) struct GroupResolution {
    pub file_paths: BTreeMap<String, PathBuf>,
    pub sync_roots: BTreeMap<String, PathBuf>,
    pub variant_groups: BTreeMap<String, Vec<PathBuf>>,
}

struct GroupWalker<'a> {
    objects: &'a Dictionary,
    project_root: &'a Path,
    pbxproj_path: &'a Path,
    visited: BTreeSet<String>,
    resolution: GroupResolution,
    diagnostics: &'a mut Vec<SwiftXcodeDiagnostic>,
}

pub(super) fn resolve_groups(
    objects: &Dictionary,
    main_group_id: &str,
    project_root: &Path,
    pbxproj_path: &Path,
    diagnostics: &mut Vec<SwiftXcodeDiagnostic>,
) -> GroupResolution {
    let mut walker = GroupWalker {
        objects,
        project_root,
        pbxproj_path,
        visited: BTreeSet::new(),
        resolution: GroupResolution::default(),
        diagnostics,
    };
    walker.walk(main_group_id, project_root);
    walker.resolution
}

impl GroupWalker<'_> {
    fn walk(&mut self, id: &str, group_dir: &Path) {
        if !self.visited.insert(id.to_string()) {
            return;
        }
        let Some(obj) = dict_entry(self.objects, id) else {
            return;
        };
        let isa = str_field(obj, "isa").unwrap_or_default();
        let Some(next_dir) = self.resolve_entry_path(obj, group_dir) else {
            return;
        };
        match isa {
            "PBXFileReference" => {
                self.resolution.file_paths.insert(id.to_string(), next_dir);
            }
            "PBXFileSystemSynchronizedRootGroup" => {
                self.resolution.sync_roots.insert(id.to_string(), next_dir);
            }
            "PBXGroup" => {
                for child_id in str_array_field(obj, "children") {
                    self.walk(child_id, &next_dir);
                }
            }
            "PBXVariantGroup" => {
                let mut variants = Vec::new();
                for child_id in str_array_field(obj, "children") {
                    self.walk(child_id, &next_dir);
                    if let Some(path) = self.resolution.file_paths.get(child_id) {
                        variants.push(path.clone());
                    }
                }
                if !variants.is_empty() {
                    self.resolution
                        .variant_groups
                        .insert(id.to_string(), variants);
                }
            }
            _ => {}
        }
    }

    fn resolve_entry_path(&mut self, obj: &Dictionary, group_dir: &Path) -> Option<PathBuf> {
        let source_tree = str_field(obj, "sourceTree").unwrap_or("<group>");
        let rel_path = str_field(obj, "path").unwrap_or_default();
        match source_tree {
            "<group>" => Some(if rel_path.is_empty() {
                group_dir.to_path_buf()
            } else {
                normalize_path(&group_dir.join(rel_path))
            }),
            "SOURCE_ROOT" => Some(if rel_path.is_empty() {
                self.project_root.to_path_buf()
            } else {
                normalize_path(&self.project_root.join(rel_path))
            }),
            "BUILT_PRODUCTS_DIR" | "SDKROOT" | "DEVELOPER_DIR" => None,
            other => {
                let isa = str_field(obj, "isa").unwrap_or_default();
                let kind = match isa {
                    "PBXFileReference" if rel_path.ends_with(".swift") => {
                        Some("Swift file reference")
                    }
                    "PBXGroup" | "PBXVariantGroup" => Some("group"),
                    "PBXFileSystemSynchronizedRootGroup" => Some("synchronized root group"),
                    _ => None,
                };
                if let Some(kind) = kind {
                    let label = if !rel_path.is_empty() {
                        rel_path
                    } else {
                        str_field(obj, "name").unwrap_or_default()
                    };
                    self.diagnostics.push(SwiftXcodeDiagnostic {
                        path: self.pbxproj_path.to_path_buf(),
                        message: format!("Unsupported `sourceTree` `{other}` for {kind} `{label}`"),
                    });
                }
                None
            }
        }
    }
}

pub(super) fn dict_entry<'a>(objects: &'a Dictionary, key: &str) -> Option<&'a Dictionary> {
    match objects.get(key)? {
        Value::Dictionary(dict) => Some(dict),
        _ => None,
    }
}

pub(super) fn str_field<'a>(dict: &'a Dictionary, key: &str) -> Option<&'a str> {
    match dict.get(key)? {
        Value::String(value) => Some(value.as_str()),
        _ => None,
    }
}

pub(super) fn str_array_field<'a>(dict: &'a Dictionary, key: &str) -> Vec<&'a str> {
    match dict.get(key) {
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(|item| match item {
                Value::String(value) => Some(value.as_str()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

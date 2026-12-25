use super::types::SwiftXcodeDiagnostic;
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::SourceStore;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default)]
pub(crate) struct ParsedWorkspace {
    pub data_path: PathBuf,
    pub xcode_projects: Vec<PathBuf>,
    pub swift_packages: Vec<PathBuf>,
}

pub(super) fn parse_workspace(
    workspace_path: &Path,
    all_files: &[PathBuf],
    sources: Option<&SourceStore>,
    diagnostics: &mut Vec<SwiftXcodeDiagnostic>,
) -> Option<ParsedWorkspace> {
    let data_path = workspace_path.join("contents.xcworkspacedata");
    let source = match SourceStore::read_prepared_or_open(sources, &data_path) {
        Ok(source) => source,
        Err(error) => {
            diagnostics.push(SwiftXcodeDiagnostic {
                path: data_path,
                message: format!(
                    "Cannot read `contents.xcworkspacedata` in configured `.xcworkspace`: {error}"
                ),
            });
            return None;
        }
    };
    parse_workspace_source(workspace_path, &data_path, &source, all_files, diagnostics)
}

pub(super) fn parse_workspace_source(
    workspace_path: &Path,
    data_path: &Path,
    source: &str,
    all_files: &[PathBuf],
    diagnostics: &mut Vec<SwiftXcodeDiagnostic>,
) -> Option<ParsedWorkspace> {
    let data_path = data_path.to_path_buf();
    let doc = match roxmltree::Document::parse(source) {
        Ok(doc) => doc,
        Err(error) => {
            diagnostics.push(SwiftXcodeDiagnostic {
                path: data_path,
                message: format!("Malformed `.xcworkspacedata` XML: {error}"),
            });
            return None;
        }
    };
    let container_dir = workspace_path.parent().unwrap_or(workspace_path);
    let mut parsed = ParsedWorkspace {
        data_path,
        ..Default::default()
    };
    walk_node(
        doc.root_element(),
        container_dir,
        workspace_path,
        container_dir,
        all_files,
        &mut parsed,
        diagnostics,
    );
    parsed.xcode_projects.sort();
    parsed.xcode_projects.dedup();
    parsed.swift_packages.sort();
    parsed.swift_packages.dedup();
    Some(parsed)
}

fn walk_node(
    node: roxmltree::Node<'_, '_>,
    current_group_dir: &Path,
    workspace_path: &Path,
    container_dir: &Path,
    all_files: &[PathBuf],
    parsed: &mut ParsedWorkspace,
    diagnostics: &mut Vec<SwiftXcodeDiagnostic>,
) {
    for child in node.children().filter(roxmltree::Node::is_element) {
        let tag = child.tag_name().name();
        if tag.eq_ignore_ascii_case("Group") {
            let next_dir = child
                .attribute("location")
                .and_then(|loc| {
                    resolve_location(
                        loc,
                        current_group_dir,
                        workspace_path,
                        container_dir,
                        &parsed.data_path,
                        diagnostics,
                    )
                })
                .unwrap_or_else(|| current_group_dir.to_path_buf());
            walk_node(
                child,
                &next_dir,
                workspace_path,
                container_dir,
                all_files,
                parsed,
                diagnostics,
            );
        } else if tag.eq_ignore_ascii_case("FileRef") {
            let Some(loc) = child.attribute("location") else {
                continue;
            };
            let Some(resolved) = resolve_location(
                loc,
                current_group_dir,
                workspace_path,
                container_dir,
                &parsed.data_path,
                diagnostics,
            ) else {
                continue;
            };
            if resolved
                .extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("xcodeproj"))
            {
                parsed.xcode_projects.push(resolved);
            } else if has_swift_manifest(&resolved, all_files) {
                parsed.swift_packages.push(resolved);
            }
        }
    }
}

fn resolve_location(
    location: &str,
    group_dir: &Path,
    workspace_path: &Path,
    container_dir: &Path,
    data_path: &Path,
    diagnostics: &mut Vec<SwiftXcodeDiagnostic>,
) -> Option<PathBuf> {
    let trimmed = location.trim();
    if let Some(rel) = trimmed.strip_prefix("group:") {
        return Some(if rel.is_empty() {
            group_dir.to_path_buf()
        } else {
            normalize_path(&group_dir.join(rel))
        });
    }
    if let Some(rel) = trimmed.strip_prefix("container:") {
        return Some(normalize_path(&container_dir.join(rel)));
    }
    if let Some(rel) = trimmed.strip_prefix("self:") {
        return Some(normalize_path(&workspace_path.join(rel)));
    }
    diagnostics.push(SwiftXcodeDiagnostic {
        path: data_path.to_path_buf(),
        message: format!("Unsupported `.xcworkspacedata` location `{trimmed}`"),
    });
    None
}

fn has_swift_manifest(dir: &Path, all_files: &[PathBuf]) -> bool {
    all_files.iter().any(|path| {
        path.parent() == Some(dir) && crate::codebase::swift::is_swift_manifest_file(path)
    })
}

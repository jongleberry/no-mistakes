use crate::fx::FxHashSet;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub(crate) fn central_package_imports(
    current: &Path,
    source: &str,
    visible_files: &FxHashSet<&Path>,
    ancestor_files: &BTreeSet<PathBuf>,
) -> Vec<PathBuf> {
    static IMPORT: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"(?is)<Import\b[^>]*>").expect("valid static MSBuild Import regex")
    });
    let Some(source) = without_xml_ignored_regions(source) else {
        return if ancestor_files.contains(current) {
            central_ancestor_files(current, ancestor_files)
        } else {
            Vec::new()
        };
    };
    let mut seen = BTreeSet::new();
    let mut imports = Vec::new();
    for matched in IMPORT.find_iter(&source) {
        let Some(project) = import_project_value(matched.as_str()) else {
            continue;
        };
        if let Some(target) = msbuild_import_target(current, project, visible_files) {
            if seen.insert(target.clone()) {
                imports.push(target);
            }
        }
    }
    imports
}

pub(super) fn central_ancestor_files(
    central: &Path,
    central_files: &BTreeSet<PathBuf>,
) -> Vec<PathBuf> {
    let Some(central_dir) = central.parent() else {
        return Vec::new();
    };
    central_files
        .iter()
        .filter(|candidate| *candidate != central)
        .filter(|candidate| {
            candidate
                .parent()
                .is_some_and(|parent| central_dir.starts_with(parent))
        })
        .cloned()
        .collect()
}

fn import_project_value(tag: &str) -> Option<&str> {
    static SDK_ATTRIBUTE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"(?is)\bSdk\s*=").expect("valid MSBuild Sdk attribute regex")
    });
    if SDK_ATTRIBUTE.is_match(tag) {
        return None;
    }
    static PROJECT_ATTRIBUTE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"(?is)\bProject\s*=\s*").expect("valid MSBuild Project attribute regex")
    });
    let value = &tag[PROJECT_ATTRIBUTE.find(tag)?.end()..];
    let quote = value.chars().next()?;
    let value = value.strip_prefix(quote)?;
    Some(value.split_once(quote)?.0)
}

fn msbuild_import_target(
    current: &Path,
    project: &str,
    visible_files: &FxHashSet<&Path>,
) -> Option<PathBuf> {
    let current_dir = current.parent()?;
    if let Some(file_name) = get_path_of_file_above_name(project) {
        let start_dir = if project.contains("..") {
            current_dir.parent()?
        } else {
            current_dir
        };
        return start_dir
            .ancestors()
            .map(|dir| dir.join(file_name))
            .find(|candidate| candidate != current && visible_files.contains(candidate.as_path()));
    }
    if project.contains("$(") {
        return None;
    }
    let target = super::resolve_msbuild_path(current_dir, project);
    (target != current && visible_files.contains(target.as_path())).then_some(target)
}

fn get_path_of_file_above_name(project: &str) -> Option<&str> {
    let (_, after) = project.split_once("GetPathOfFileAbove")?;
    let after = after.trim_start().strip_prefix('(')?.trim_start();
    let quote = after.chars().next().filter(|ch| matches!(ch, '\'' | '"'))?;
    let name = after.strip_prefix(quote)?.split_once(quote)?.0.trim();
    (!name.is_empty() && !name.contains("$(")).then_some(name)
}

fn without_xml_ignored_regions(source: &str) -> Option<String> {
    let mut remaining = source;
    let mut result = String::with_capacity(source.len());
    while let Some((start, terminator, prefix_len)) = ignored_region_start(remaining) {
        result.push_str(&remaining[..start]);
        let after_start = &remaining[start + prefix_len..];
        let end = after_start.find(terminator)?;
        remaining = &after_start[end + terminator.len()..];
    }
    result.push_str(remaining);
    Some(result)
}

fn ignored_region_start(source: &str) -> Option<(usize, &str, usize)> {
    match (source.find("<!--"), source.find("<![CDATA[")) {
        (Some(comment), Some(cdata)) if comment < cdata => Some((comment, "-->", 4)),
        (Some(_), Some(cdata)) => Some((cdata, "]]>", 9)),
        (Some(comment), None) => Some((comment, "-->", 4)),
        (None, Some(cdata)) => Some((cdata, "]]>", 9)),
        (None, None) => None,
    }
}

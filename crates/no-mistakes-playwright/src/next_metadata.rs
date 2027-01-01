use std::path::{Path, PathBuf};

use crate::next_metadata_classification::{classify, static_parent_pattern, MetadataKind};
use no_mistakes_invocation::RepoPath;
use no_mistakes_ts_analysis::routes as core_routes;
use no_mistakes_ts_facts::path_norm::normalize_path;

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MetadataRoute {
    pub file: PathBuf,
    pub path: String,
    pub omitted_generated_export: Option<&'static str>,
}

/// Collect Next.js metadata files using the same route-segment normalization as
/// the existing App Router discovery. Callers supply visibility and export facts.
pub fn collect_metadata_routes(
    route_root: &Path,
    visible_paths: &[PathBuf],
    mut has_export: impl FnMut(&Path, &str) -> bool,
) -> Vec<MetadataRoute> {
    let route_root = normalize_path(route_root);
    let mut routes = visible_paths
        .iter()
        .filter_map(|file| metadata_route(&route_root, file, &mut has_export))
        .collect::<Vec<_>>();
    routes.sort_by(|a, b| a.file.cmp(&b.file));
    routes
}

fn metadata_route(
    route_root: &Path,
    file: &Path,
    has_export: &mut impl FnMut(&Path, &str) -> bool,
) -> Option<MetadataRoute> {
    let normalized;
    let (file, relative) = match file.strip_prefix(route_root) {
        Ok(relative) => (file, relative),
        Err(_) => {
            normalized = normalize_path(file);
            (
                normalized.as_path(),
                normalized.strip_prefix(route_root).ok()?,
            )
        }
    };
    if relative.as_os_str().is_empty() || excluded_directory(relative) {
        return None;
    }
    let metadata = classify(relative.file_name()?.to_str()?)?;
    let parent = relative.parent().unwrap_or_else(|| Path::new(""));
    let pattern = core_routes::path_to_route_pattern(&parent.join("page.tsx"));
    let parent_pattern = if metadata.dynamic {
        pattern
    } else {
        static_parent_pattern(&pattern)
    };
    if metadata.root_only() && !parent.as_os_str().is_empty() {
        return None;
    }
    let filename = metadata_filename(metadata, metadata_hash(parent).as_deref());
    let path = join_route(&parent_pattern, &filename);
    let omitted_generated_export = omitted_generated_export(metadata, &file, has_export);
    Some(MetadataRoute {
        file: file.to_path_buf(),
        path,
        omitted_generated_export,
    })
}

fn excluded_directory(relative: &Path) -> bool {
    relative
        .parent()
        .into_iter()
        .flat_map(Path::components)
        .any(|component| {
            component
                .as_os_str()
                .to_str()
                .is_some_and(|name| name.starts_with('.') || name.starts_with('_'))
        })
}

fn omitted_generated_export(
    metadata: crate::next_metadata_classification::MetadataFile<'_>,
    file: &Path,
    has_export: &mut impl FnMut(&Path, &str) -> bool,
) -> Option<&'static str> {
    if !metadata.dynamic {
        return None;
    }
    match metadata.kind {
        MetadataKind::Sitemap if has_export(file, "generateSitemaps") => Some("generateSitemaps"),
        MetadataKind::Image if has_export(file, "generateImageMetadata") => {
            Some("generateImageMetadata")
        }
        _ => None,
    }
}

fn metadata_hash(parent: &Path) -> Option<String> {
    let raw = RepoPath::slash_os_display(parent);
    if !raw.split('/').any(is_special_segment) {
        return None;
    }
    let mut hash = 5381u32;
    for unit in format!("/{raw}").encode_utf16() {
        hash = hash
            .wrapping_shl(5)
            .wrapping_add(hash)
            .wrapping_add(u32::from(unit));
    }
    let mut out = base36(hash);
    out.truncate(6);
    Some(out)
}

fn is_special_segment(segment: &str) -> bool {
    (segment.starts_with('@') && segment != "@children")
        || (segment.starts_with('(') && segment.ends_with(')'))
}

fn base36(mut value: u32) -> String {
    let mut out = Vec::new();
    loop {
        out.push(char::from_digit(value % 36, 36).unwrap());
        value /= 36;
        if value == 0 {
            return out.iter().rev().collect();
        }
    }
}

fn metadata_filename(
    metadata: crate::next_metadata_classification::MetadataFile<'_>,
    hash: Option<&str>,
) -> String {
    let base = match metadata.kind {
        MetadataKind::Robots if metadata.dynamic => "robots.txt".to_string(),
        MetadataKind::Manifest if metadata.dynamic => "manifest.webmanifest".to_string(),
        MetadataKind::Sitemap => "sitemap.xml".to_string(),
        MetadataKind::Image if metadata.dynamic => metadata.stem.to_string(),
        _ => format!("{}.{}", metadata.stem, metadata.extension),
    };
    let Some(hash) = hash.filter(|_| metadata.kind != MetadataKind::Sitemap) else {
        return base;
    };
    if let Some((stem, extension)) = base.rsplit_once('.') {
        format!("{stem}-{hash}.{extension}")
    } else {
        format!("{base}-{hash}")
    }
}

fn join_route(parent: &str, filename: &str) -> String {
    if parent == "/" {
        format!("/{filename}")
    } else {
        format!("{parent}/{filename}")
    }
}

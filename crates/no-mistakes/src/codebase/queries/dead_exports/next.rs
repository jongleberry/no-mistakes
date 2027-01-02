use super::super::shared::Target;
use crate::codebase::package_deps::{dependency_entries_from_source_store, ALL_DEPENDENCY_FIELDS};
use crate::codebase::ts_symbols::Export;
use crate::config::v2::schema::{NoMistakesConfig, ProjectType};

mod entries;

/// A filename alone cannot establish that Next owns this package.
pub(super) fn contract(
    target: &Target,
    export: &Export,
    config: &NoMistakesConfig,
) -> Option<&'static str> {
    let file = &target.abs_file;
    let stem = file.file_stem()?.to_str()?;
    let ext = file.extension()?.to_str()?;
    let reason = file_contract(stem, ext, export)?;
    let manifest = manifest(target)?;
    // A Next app can share a package manifest with sibling projects.
    let package = manifest.parent()?;
    let root = config
        .projects
        .values()
        .filter(|project| project.type_ == Some(ProjectType::Nextjs))
        .filter_map(|project| project.root.as_deref())
        .map(|path| {
            crate::codebase::ts_resolver::normalize_path(&crate::config::resolve(
                &target.root,
                std::path::Path::new(path),
            ))
        })
        .filter(|dir| dir.starts_with(package) && file.starts_with(dir))
        .max_by_key(|dir| dir.components().count());
    let root = root.as_deref().unwrap_or(package);
    if reason == "next-config" {
        if file.parent()? != root {
            return None;
        }
    } else if entries::project_file(stem) {
        let dir = file.parent()?.strip_prefix(root).ok()?;
        if !dir.as_os_str().is_empty() && dir != std::path::Path::new("src") {
            return None;
        }
    } else {
        let rel = file.strip_prefix(root).ok()?;
        // A top-level app directory takes precedence over src/app.
        if rel.starts_with("src/app") {
            let primary = no_mistakes_invocation::RepoPath::resolve_os_path(root, "app");
            if target
                .visible_files()
                .iter()
                .any(|path| path.starts_with(&primary))
            {
                return None;
            }
        }
        let app = rel
            .strip_prefix("app")
            .or_else(|_| rel.strip_prefix("src/app"))
            .ok()?;
        if matches!(
            stem,
            "global-error" | "global-not-found" | "robots" | "manifest"
        ) && app.components().count() != 1
        {
            return None;
        }
        if app
            .iter()
            .any(|part| part.as_encoded_bytes().starts_with(b"_"))
        {
            return None;
        }
    }
    dependency_entries_from_source_store(&manifest, ALL_DEPENDENCY_FIELDS, &target.sources)
        .iter()
        .any(|dep| dep.name == "next" && entries::supported(stem, export, &dep.specifier))
        .then_some(reason)
}

fn file_contract(stem: &str, ext: &str, export: &Export) -> Option<&'static str> {
    if export.is_type_only {
        return None;
    }
    let default = is_default_value(export);
    if stem == "next.config" {
        return (default && matches!(ext, "ts" | "js" | "mjs")).then_some("next-config");
    }
    if !matches!(ext, "js" | "jsx" | "ts" | "tsx") {
        return None;
    }
    if entries::project_file(stem) {
        return entries::reason(stem, ext, export);
    }
    let name = export.name.as_str();
    let segment = matches!(
        name,
        "dynamic"
            | "dynamicParams"
            | "revalidate"
            | "fetchCache"
            | "runtime"
            | "preferredRegion"
            | "maxDuration"
    );
    match stem {
        "page" | "layout" => {
            // Next reads page and layout values without an application import.
            let named = matches!(
                name,
                "metadata"
                    | "generateMetadata"
                    | "viewport"
                    | "generateViewport"
                    | "generateStaticParams"
                    | "experimental_ppr"
                    | "ensureStatic"
                    | "instant"
                    | "prefetch"
            );
            (default || segment || named).then_some(if stem == "layout" {
                "next-layout"
            } else {
                "next-page"
            })
        }
        "template" | "loading" | "error" | "global-error" | "not-found" | "default"
        | "forbidden" | "unauthorized" | "global-not-found" => default.then_some("next-component"),
        // A default function named GET does not provide a named GET export.
        "route" => (!default
            && (is_route_method(export) || segment || name == "generateStaticParams"))
            .then_some("next-route"),
        "robots" | "manifest" | "sitemap" => {
            (default || segment || (stem == "sitemap" && name == "generateSitemaps"))
                .then_some("next-metadata")
        }
        _ => {
            let image = stem
                .strip_suffix(|c: char| c.is_ascii_digit())
                .unwrap_or(stem);
            let social = matches!(image, "opengraph-image" | "twitter-image");
            let named = matches!(name, "size" | "contentType" | "generateImageMetadata")
                || (social && name == "alt");
            ((social || matches!(image, "icon" | "apple-icon")) && (default || segment || named))
                .then_some("next-metadata")
        }
    }
}

pub(super) fn manifest(target: &Target) -> Option<std::path::PathBuf> {
    manifests(target).next()
}

pub(super) fn manifests(target: &Target) -> impl Iterator<Item = std::path::PathBuf> + '_ {
    target
        .abs_file
        .ancestors()
        .skip(1)
        .take_while(|p| p.starts_with(&target.root))
        .map(|dir| dir.join("package.json"))
        .filter(|path| target.visible_files().contains(path))
}

pub(super) fn is_route_method(export: &Export) -> bool {
    !export.is_type_only
        && matches!(
            export.name.as_str(),
            "GET" | "POST" | "PUT" | "PATCH" | "DELETE" | "HEAD" | "OPTIONS"
        )
}

pub(super) fn is_default_value(export: &Export) -> bool {
    !export.is_type_only
        && (export.kind == crate::codebase::ts_symbols::ExportKind::Default
            || export.name == "default")
}

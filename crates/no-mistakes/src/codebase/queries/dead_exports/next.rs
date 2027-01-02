use super::super::shared::Target;
use crate::codebase::package_deps::{dependency_entries_from_source_store, ALL_DEPENDENCY_FIELDS};
use crate::codebase::ts_symbols::Export;
use crate::config::v2::schema::{NoMistakesConfig, ProjectType};

/// A filename alone cannot establish that Next owns this package.
pub(super) fn contract(
    target: &Target,
    export: &Export,
    config: &NoMistakesConfig,
) -> Option<&'static str> {
    let file = &target.abs_file;
    let reason = match file.file_name()?.to_str()? {
        "next.config.js" | "next.config.mjs" | "next.config.ts" => "next-config",
        "page.tsx" | "page.jsx" | "page.js" | "page.ts" => "next-page",
        "route.tsx" | "route.jsx" | "route.js" | "route.ts" => "next-route",
        _ => return None,
    };
    let applies = match reason {
        "next-route" => is_route_method(export),
        "next-page" => is_default_value(export) || is_page_export(export),
        _ => is_default_value(export),
    };
    if !applies {
        return None;
    }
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
        if app
            .iter()
            .any(|part| part.as_encoded_bytes().starts_with(b"_"))
        {
            return None;
        }
    }
    dependency_entries_from_source_store(&manifest, ALL_DEPENDENCY_FIELDS, &target.sources)
        .iter()
        .any(|dep| dep.name == "next")
        .then_some(reason)
}

// Next reads these values from the page module without an import in user code.
fn is_page_export(export: &Export) -> bool {
    !export.is_type_only
        && matches!(
            export.name.as_str(),
            "metadata"
                | "generateMetadata"
                | "viewport"
                | "generateViewport"
                | "generateStaticParams"
                | "dynamic"
                | "dynamicParams"
                | "revalidate"
                | "fetchCache"
                | "runtime"
                | "preferredRegion"
                | "maxDuration"
        )
}

pub(super) fn manifest(target: &Target) -> Option<std::path::PathBuf> {
    target
        .abs_file
        .ancestors()
        .skip(1)
        .take_while(|p| p.starts_with(&target.root))
        .map(|dir| dir.join("package.json"))
        .find(|path| target.visible_files().contains(path))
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

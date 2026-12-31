use super::{next, Export, Target};
use crate::codebase::package_deps::{dependency_entries_from_source_store, ALL_DEPENDENCY_FIELDS};
use nodejs_semver::Range;
use std::path::Path;

#[cfg(test)]
mod tests;

/// Frameworks load these names without a source import. Only the nearest
/// package can opt its default source directories into a contract.
pub(super) fn contract(target: &Target, export: &Export) -> Option<&'static str> {
    let file = &target.abs_file;
    if export.is_type_only || !matches!(file.extension()?.to_str()?, "ts" | "js") {
        return None;
    }
    let stem = file.file_stem()?.to_str()?;
    if stem.ends_with(".d") && file.extension()? == "ts" {
        return None;
    }
    let manifest = next::manifest(target)?;
    let src = manifest.parent()?.join("src");
    let rel = file.strip_prefix(&src).ok()?;
    let name = export.name.as_str();
    let method = next::is_route_method(export);
    let (package, reason) = if kit_export(rel, stem, name, method) {
        ("@sveltejs/kit", "sveltekit-route")
    } else if let Ok(page) = rel.strip_prefix("pages") {
        if !astro_endpoint(page, name, method) {
            return None;
        }
        ("astro", "astro-endpoint")
    } else if name == "onRequest" && middleware(target, &src, rel) {
        ("astro", "astro-endpoint")
    } else if name == "collections" && rel.with_extension("") == Path::new("content.config") {
        ("astro", "astro-content")
    } else {
        return None;
    };
    dependency_entries_from_source_store(&manifest, ALL_DEPENDENCY_FIELDS, &target.sources)
        .iter()
        .any(|dep| dep.name == package && supports_export(name, &dep.specifier))
        .then_some(reason)
}

// Kit 3 replaced matcher files with one params module and folded validation
// errors into handleError. A catalog or workspace reference alone cannot rule
// out either major.
fn supports_export(name: &str, specifier: &str) -> bool {
    let major = match name {
        "match" | "handleValidationError" => "2",
        "params" => ">=3",
        _ => return true,
    };
    Range::parse(specifier).map_or(true, |range| {
        range.allows_any(&Range::parse(major).expect("valid Kit major"))
    })
}

fn kit_export(rel: &Path, stem: &str, name: &str, method: bool) -> bool {
    if rel.starts_with("routes") {
        return match stem {
            "+server" => {
                method
                    || matches!(
                        name,
                        "fallback" | "prerender" | "config" | "entries" | "trailingSlash"
                    )
            }
            "+page" | "+page.server" | "+layout" | "+layout.server" => match name {
                "load" | "prerender" | "ssr" | "csr" | "trailingSlash" | "config" => true,
                "entries" => matches!(stem, "+page" | "+page.server"),
                "actions" => stem == "+page.server",
                _ => false,
            },
            _ => false,
        };
    }
    if name == "params" {
        let module = rel.with_extension("");
        return module == Path::new("params") || module == Path::new("params/index");
    }
    if rel.parent() == Some(Path::new("params")) {
        return name == "match" && stem.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    }
    if rel.parent() != Some(Path::new("")) {
        return false;
    }
    match stem {
        "hooks.server" => matches!(
            name,
            "handle" | "handleFetch" | "handleError" | "handleValidationError" | "init"
        ),
        "hooks.client" => matches!(name, "handleError" | "init"),
        "hooks" => matches!(name, "reroute" | "transport"),
        _ => false,
    }
}

fn astro_endpoint(page: &Path, name: &str, method: bool) -> bool {
    if page
        .iter()
        .any(|part| part.as_encoded_bytes().starts_with(b"_"))
    {
        return false;
    }
    method
        || matches!(name, "ALL" | "prerender")
        || (name == "getStaticPaths"
            && page.iter().any(|part| {
                part.to_str()
                    .and_then(|segment| segment.split_once('['))
                    .is_some_and(|(_, rest)| rest.contains(']'))
            }))
}

// Astro resolves src/middleware through Vite. Vite tries each extension in this
// order, then the directory index, and Astro loads only the first match.
fn middleware(target: &Target, src: &Path, rel: &Path) -> bool {
    ["middleware", "middleware/index"]
        .iter()
        .flat_map(|module| ["mjs", "js", "mts", "ts"].map(|ext| format!("{module}.{ext}")))
        .find(|file| target.visible_files().contains(&src.join(file)))
        .is_some_and(|file| rel == Path::new(&file))
}

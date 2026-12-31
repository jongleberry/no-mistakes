use super::{next, Export, Target};
use crate::codebase::package_deps::{dependency_entries_from_source_store, ALL_DEPENDENCY_FIELDS};

/// File routers load these names without a source-level import. Scope them to
/// the nearest package and default source directories, like the Next contract.
pub(super) fn contract(target: &Target, export: &Export) -> Option<&'static str> {
    let file = &target.abs_file;
    if export.is_type_only || !matches!(file.extension()?.to_str()?, "ts" | "js") {
        return None;
    }
    let name = export.name.as_str();
    let method = next::is_route_method(export);
    if !method && !matches!(name, "load" | "entries" | "prerender" | "collections") {
        return None;
    }
    let manifest = next::manifest(target)?;
    let rel = file.strip_prefix(manifest.parent()?).ok()?;
    let (package, reason) = if rel.starts_with("src/routes") {
        match (file.file_stem()?.to_str()?, name) {
            ("+page.server", "load" | "entries" | "prerender") => {}
            ("+server", _) if method => {}
            _ => return None,
        }
        ("@sveltejs/kit", "sveltekit-route")
    } else if let Ok(page) = rel.strip_prefix("src/pages") {
        if !method
            || page
                .iter()
                .any(|part| part.as_encoded_bytes().starts_with(b"_"))
        {
            return None;
        }
        ("astro", "astro-endpoint")
    } else if name == "collections"
        && rel.parent()? == std::path::Path::new("src")
        && file.file_stem()? == "content.config"
    {
        ("astro", "astro-content")
    } else {
        return None;
    };
    dependency_entries_from_source_store(&manifest, ALL_DEPENDENCY_FIELDS, &target.sources)
        .iter()
        .any(|dep| dep.name == package)
        .then_some(reason)
}

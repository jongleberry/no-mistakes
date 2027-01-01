use crate::codebase::dependencies::graph::TsFactLookup;
use crate::codebase::ts_resolver::{is_declaration_path, relative_target_from_inventory};
use no_mistakes_playwright::next_metadata::{
    MetadataExportCheck, MetadataExportUnverified, MetadataRoute, MetadataRouteOmission,
};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};

/// Unknown star targets or unreadable modules may hide runtime ids. Only
/// publish a fixed address after every reachable runtime star is verified.
pub(crate) fn generator_lookup<'a>(
    facts: &'a dyn TsFactLookup,
    files: &'a [PathBuf],
) -> impl FnMut(&Path, &str) -> MetadataExportCheck + 'a {
    let visible = std::cell::LazyCell::new(|| {
        files
            .iter()
            .map(PathBuf::as_path)
            .collect::<crate::fx::FxHashSet<_>>()
    });
    move |file, name| {
        let mut pending = VecDeque::from([file.to_owned()]);
        let mut seen = crate::fx::PathSet::default();
        let mut unverified = None;
        while let Some(path) = pending.pop_front() {
            if !seen.insert(path.clone()) {
                continue;
            }
            let Some(module) = facts.get_ts_facts(&path) else {
                unverified.get_or_insert_with(|| MetadataExportUnverified::UnreadableModule(path));
                continue;
            };
            if module.operational_error.is_some() {
                unverified.get_or_insert_with(|| MetadataExportUnverified::UnreadableModule(path));
                continue;
            }
            if module.parse_error.is_some() {
                unverified.get_or_insert_with(|| MetadataExportUnverified::UnparseableModule(path));
                continue;
            }
            let exports = &module.next_metadata_exports;
            if exports.has(name) {
                return MetadataExportCheck::Found;
            }
            for source in &exports.stars {
                let Some(target) = relative_target_from_inventory(&path, source, |candidate| {
                    visible.contains(candidate)
                })
                .filter(|target| !is_declaration_path(target)) else {
                    unverified.get_or_insert_with(|| MetadataExportUnverified::UnresolvedStar {
                        importer: path.clone(),
                        specifier: source.clone(),
                    });
                    continue;
                };
                pending.push_back(target);
            }
        }
        unverified.map_or(MetadataExportCheck::Absent, MetadataExportCheck::Unverified)
    }
}

pub(super) fn omission_diagnostic(
    root: &Path,
    metadata: &MetadataRoute,
    omission: MetadataRouteOmission,
) -> String {
    match omission {
        MetadataRouteOmission::GeneratedExport(export) => format!(
            "Unanalyzable Next.js metadata route `{}`: `{export}` generates route ids at runtime; the route is omitted",
            metadata.path
        ),
        MetadataRouteOmission::Unverified(MetadataExportUnverified::UnreadableModule(path)) => {
            let file = crate::server_routes::source::relative_string(root, &path);
            format!(
                "Unanalyzable Next.js metadata route `{}`: could not read `{file}`; the route is omitted",
                metadata.path
            )
        }
        MetadataRouteOmission::Unverified(MetadataExportUnverified::UnparseableModule(path)) => {
            let file = crate::server_routes::source::relative_string(root, &path);
            format!(
                "Unanalyzable Next.js metadata route `{}`: could not parse `{file}`; the route is omitted",
                metadata.path
            )
        }
        MetadataRouteOmission::Unverified(MetadataExportUnverified::UnresolvedStar {
            importer,
            specifier,
        }) if importer == metadata.file => format!(
            "Unanalyzable Next.js metadata route `{}`: could not resolve `export * from \"{specifier}\"`; the route is omitted",
            metadata.path
        ),
        MetadataRouteOmission::Unverified(MetadataExportUnverified::UnresolvedStar {
            importer,
            specifier,
        }) => {
            let file = crate::server_routes::source::relative_string(root, &importer);
            format!(
                "Unanalyzable Next.js metadata route `{}`: could not resolve `export * from \"{specifier}\"` in `{file}`; the route is omitted",
                metadata.path
            )
        }
    }
}

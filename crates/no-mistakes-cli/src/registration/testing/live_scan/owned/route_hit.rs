use super::{forms, normalize_path, ImportKind, Path, PathProvenance, RouteHit, RouteKind};

pub(in crate::registration::testing::live_scan::owned) fn site_import_kind(
    kind: RouteKind,
) -> Option<ImportKind> {
    match kind {
        RouteKind::Namespace
        | RouteKind::Default
        | RouteKind::Dynamic
        | RouteKind::ViMock
        | RouteKind::ViImport => Some(ImportKind::Static),
        RouteKind::Require => Some(ImportKind::Require),
        RouteKind::NonDirect => None,
    }
}

pub(in crate::registration::testing::live_scan::owned) fn load_kinds(
    provenance: &PathProvenance,
    imports: &[no_mistakes_core::codebase::ts_source::module_facts::ModuleImport],
    specifier: &str,
) -> Vec<ImportKind> {
    let mut kinds = Vec::new();
    for site in &provenance.route_sites {
        if site.detail == specifier {
            if let Some(kind) = site_import_kind(site.kind) {
                if !kinds.contains(&kind) {
                    kinds.push(kind);
                }
            }
        }
    }
    if !kinds.contains(&ImportKind::Static)
        && imports.iter().any(|import| {
            import.specifier == specifier
                && import.bindings.iter().any(|binding| {
                    !binding.type_only
                        && binding.kind == "named"
                        && binding.imported != "default"
                        && provenance.value_refs.contains(&binding.local)
                })
        })
    {
        kinds.push(ImportKind::Static);
    }
    if kinds.is_empty() {
        kinds.push(ImportKind::Static);
    }
    kinds
}

pub(in crate::registration::testing::live_scan::owned) fn specifier_line_for_kind(
    provenance: &PathProvenance,
    imports: &[no_mistakes_core::codebase::ts_source::module_facts::ModuleImport],
    source: &str,
    specifier: &str,
    kind: ImportKind,
) -> u32 {
    provenance
        .route_sites
        .iter()
        .filter(|site| site.detail == specifier && site_import_kind(site.kind) == Some(kind))
        .map(|site| site.line)
        .min()
        .unwrap_or_else(|| specifier_line(provenance, imports, source, specifier))
}

/// Line of the import that names `specifier`. Recorded lines survive a dropped source.
pub(in crate::registration::testing::live_scan::owned) fn specifier_line(
    provenance: &PathProvenance,
    imports: &[no_mistakes_core::codebase::ts_source::module_facts::ModuleImport],
    source: &str,
    specifier: &str,
) -> u32 {
    if let Some(line) = provenance.import_lines.get(specifier).copied() {
        return line;
    }
    let from_source = (!source.is_empty()).then(|| {
        imports
            .iter()
            .filter(|import| import.specifier == specifier)
            .map(|import| {
                no_mistakes_core::codebase::ts_source::byte_offset_to_line(
                    source,
                    import.span.start as usize,
                )
            })
            .min()
    });
    from_source.flatten().unwrap_or_else(|| {
        provenance
            .route_sites
            .iter()
            .filter(|site| site.detail == specifier)
            .map(|site| site.line)
            .min()
            .unwrap_or(1)
    })
}

pub(super) fn push(
    hits: &mut Vec<RouteHit>,
    file: &Path,
    start: u32,
    line: u32,
    kind: RouteKind,
    detail: &str,
    target: &Path,
) {
    for target in forms(target) {
        hits.push(RouteHit {
            file: file.to_path_buf(),
            start,
            line,
            kind,
            detail: detail.to_string(),
            target,
            symbol: None,
        });
    }
}

impl RouteHit {
    pub(in super::super) fn selected(
        file: &Path,
        site: &no_mistakes_core::codebase::ts_source::module_facts::arguments::RouteSite,
        target: &Path,
        symbol: String,
    ) -> Self {
        Self {
            file: file.to_path_buf(),
            start: site.start,
            line: site.line,
            kind: site.kind,
            detail: site.detail.clone(),
            target: normalize_path(target),
            symbol: Some(symbol),
        }
    }
}

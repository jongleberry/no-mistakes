use super::{FileFactsMap, Framework, GlobSet, MetadataApp, Path, PathBuf, RouteSite};
use crate::codebase::dependencies::graph::TsFactLookup;
use crate::codebase::ts_routes::defs_frontend::path_to_route_pattern;
use crate::codebase::ts_symbols::{
    find_runtime_export, runtime_export_origin, runtime_exports, ExportOrigin,
};

pub(super) fn relative<'a>(app: &MetadataApp, file: &'a Path) -> Option<&'a Path> {
    if !matches!(
        file.file_name()?.to_str()?,
        "route.ts" | "route.tsx" | "route.js" | "route.jsx"
    ) {
        return None;
    }
    let relative = file.strip_prefix(&app.route_root).ok()?;
    (!relative
        .iter()
        .any(|part| part.as_encoded_bytes().starts_with(b"_")))
    .then_some(relative)
}

pub(super) fn merge(
    root: &Path,
    app: &MetadataApp,
    files: &[PathBuf],
    facts: &mut FileFactsMap,
    prepared: &dyn TsFactLookup,
    mount: Result<&str, ()>,
    filter: Option<&GlobSet>,
) {
    for file in files {
        let Some(relative) = relative(app, file) else {
            continue;
        };
        if filter.is_some_and(|filter| !filter.is_match(file.strip_prefix(root).unwrap_or(file))) {
            continue;
        }
        let Some(module) = prepared.get_ts_facts(file) else {
            continue;
        };
        if module.parse_error.is_some() || module.operational_error.is_some() {
            facts
                .entry(file.clone())
                .or_default()
                .diagnostics
                .push((1, "Cannot read Next.js route handlers".into()));
            continue;
        }
        let Some(symbols) = module.symbols.as_deref() else {
            continue;
        };
        for export in runtime_exports(symbols) {
            if let Some(ExportOrigin::Star { source }) = runtime_export_origin(symbols, export) {
                facts.entry(file.clone()).or_default().diagnostics.push((
                    export.line as usize,
                    format!("Cannot determine Next.js handlers from `export * from \"{source}\"`. Export HTTP methods by name."),
                ));
            }
        }
        for verb in ["GET", "HEAD", "POST", "PUT", "PATCH", "DELETE", "OPTIONS"] {
            let Some(export) = find_runtime_export(symbols, verb) else {
                continue;
            };
            let entry = facts.entry(file.clone()).or_default();
            let line = export.line as usize;
            let Ok(prefix) = mount else {
                entry.diagnostics.push((
                    line,
                    format!("Cannot resolve Next.js basePath for {verb} handler"),
                ));
                continue;
            };
            let path =
                super::super::normalize::join_paths(prefix, &path_to_route_pattern(relative));
            entry.routes.push(RouteSite {
                file: file.clone(),
                line,
                binding: "next-handler".into(),
                method: verb.to_ascii_lowercase(),
                raw_path: path.clone(),
                path,
                query_params: Vec::new(),
                framework: Framework::Nextjs,
                implicit_head: false,
            });
        }
    }
}

use super::{Path, CheckFactMap, HashSet, ImportResolution, PathBuf, relative_slash_path, component_key, ExportKind, normalize_path};
use crate::codebase::ts_symbols::{Export, FileSymbols};

pub(in crate::codebase::rules::require_storybook_stories) fn resolve_component_key(
    project_root: &Path,
    shared: &CheckFactMap,
    file: &Path,
    export_name: &str,
    component_keys: &HashSet<String>,
    resolver: &dyn ImportResolution,
    state: (
        &mut HashSet<(PathBuf, String)>,
        Option<&super::super::source_failures::SourceFailures<'_>>,
    ),
) -> Option<String> {
    let (visiting, demand) = state;
    if !file.starts_with(project_root) {
        return None;
    }
    if let Some(demand) = demand {
        demand.require(file);
    }
    let project_file = relative_slash_path(project_root, file);
    let direct = component_key(&project_file, export_name);
    if component_keys.contains(&direct) {
        return Some(direct);
    }
    if !visiting.insert((file.to_path_buf(), export_name.to_string())) {
        return None;
    }
    if let Some(demand) = demand {
        demand.require_symbols(file);
    }
    let facts = shared.ts.get(file)?;
    let symbols = facts.symbols.as_ref()?;
    for export in &symbols.exports {
        let Some((source, target_name)) = export_origin(symbols, export, export_name) else {
            continue;
        };
        // `export * from "some-library"` says nothing about the exports after it.
        let Some(target_path) = resolver.resolve(source, file).map(|p| normalize_path(&p)) else {
            continue;
        };
        if let Some(key) = resolve_component_key(
            project_root,
            shared,
            &target_path,
            target_name,
            component_keys,
            resolver,
            (visiting, demand),
        ) {
            return Some(key);
        }
    }
    None
}

/// The import source and the name in it that `export` passes on as
/// `export_name`: `export { A } from "./a"`, or `import { A } from "./a"` with
/// a separate `export { A }` or `export default A`.
fn export_origin<'a>(
    symbols: &'a FileSymbols,
    export: &'a Export,
    export_name: &'a str,
) -> Option<(&'a str, &'a str)> {
    // A default export is recorded under the name of its local binding.
    let public = match export.kind {
        ExportKind::Default => "default",
        _ => &export.name,
    };
    if export.is_type_only || (public != export_name && public != "*") {
        return None;
    }
    if let ExportKind::ReExport { source, imported } = &export.kind {
        let name = if imported == "*" { export_name } else { imported };
        return Some((source, name));
    }
    let local = export.local.as_ref().unwrap_or(&export.name);
    let import = symbols
        .imports
        .iter()
        .find(|import| import.local == *local && !import.is_type_only && import.imported != "*")?;
    Some((&import.source, &import.imported))
}

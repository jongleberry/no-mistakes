use super::{
    component_key, normalize_path, relative_slash_path, CheckFactMap, HashSet, ImportResolution,
    Path, PathBuf,
};
use crate::codebase::ts_symbols::{
    find_runtime_export, runtime_export_origin, runtime_star_sources, ExportOrigin,
};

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
    // As in ES modules, a named runtime export hides a star export of the same
    // name, and `export *` never passes on `default`.
    if let Some(export) = find_runtime_export(symbols, export_name) {
        // A single binding imported from `export * as Ns` or
        // `import * as Ns; export { Ns }` is a namespace object, not a component.
        let Some(ExportOrigin::Named { source, imported }) = runtime_export_origin(symbols, export)
        else {
            return None;
        };
        let target_path = resolver.resolve(source, file).map(|p| normalize_path(&p))?;
        return resolve_component_key(
            project_root,
            shared,
            &target_path,
            imported,
            component_keys,
            resolver,
            (visiting, demand),
        );
    }
    if export_name == "default" {
        return None;
    }
    for source in runtime_star_sources(symbols) {
        // `export * from "some-library"` says nothing about the exports after it.
        let Some(target_path) = resolver.resolve(source, file).map(|p| normalize_path(&p)) else {
            continue;
        };
        if let Some(key) = resolve_component_key(
            project_root,
            shared,
            &target_path,
            export_name,
            component_keys,
            resolver,
            (visiting, demand),
        ) {
            return Some(key);
        }
    }
    None
}

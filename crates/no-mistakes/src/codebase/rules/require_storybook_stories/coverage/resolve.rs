use super::{
    component_key, normalize_path, relative_slash_path, CheckFactMap, HashSet, ImportResolution,
    Path, PathBuf,
};
use crate::codebase::ts_symbols::{
    find_runtime_export, runtime_export_origin, runtime_star_sources, ExportOrigin,
};

pub(in crate::codebase::rules::require_storybook_stories) fn resolve_component_key<
    S: std::hash::BuildHasher,
>(
    project_root: &Path,
    shared: &CheckFactMap,
    file: &Path,
    export_name: &str,
    component_keys: &HashSet<String, S>,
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
        let (source, imported) = match runtime_export_origin(symbols, export)? {
            ExportOrigin::Named { source, imported } => (source, imported),
            // `export * as Tabs from "./Tabs"` (and `import * as Panel from "./Panel"; export { Panel }`)
            // are rendered in stories as `<Tabs.Tabs />` / `<Panel.Panel />`. The rule does not
            // track JSX member names here, so look up `export_name` in `source`
            // to avoid false findings on namespace-re-exported components.
            ExportOrigin::Namespace { source } | ExportOrigin::Star { source } => {
                (source, export_name)
            }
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

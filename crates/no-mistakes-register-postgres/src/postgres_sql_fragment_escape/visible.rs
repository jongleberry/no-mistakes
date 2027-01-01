use super::alias::{hop, hop_kind, source_alias};
use super::fragments::{dedup, Catalog, Fragment};
use super::modules::module_file;
use super::tags::{exported_name, imported_with_kind};
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::dependencies::extract::{ExportedBinding, ImportKind};
use no_mistakes_core::codebase::dependencies::graph::{DepGraph, TsFactLookup};
use no_mistakes_core::codebase::ts_source::facts::TsFileFacts;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

pub(super) type ImportVisibility = dashmap::DashMap<
    (PathBuf, Option<String>),
    Arc<OnceLock<Vec<Fragment>>>,
    rustc_hash::FxBuildHasher,
>;

// A catalog belongs to one scan. Resolve the importer, load kind and gaps
// first. Only complete root lookups can be shared. Recursive visibility
// depends on cycle guards and the exports shadowed along the current path.
pub(super) fn imported(
    catalog: &Catalog,
    graph: Option<&DepGraph>,
    facts: &CheckFactMap,
    module: PathBuf,
    name: Option<String>,
) -> Vec<Fragment> {
    let key = (module, name);
    if let Some(found) = catalog
        .imports
        .get(&key)
        .and_then(|slot| slot.get().cloned())
    {
        return found;
    }
    // Release the shard before following re-exports. Recursive calls use
    // visible/visible_all directly and never wait on another import slot.
    let slot = Arc::clone(catalog.imports.entry(key.clone()).or_default().value());
    slot.get_or_init(|| match key.1 {
        Some(name) => visible(catalog, graph, facts, &key.0, &name, &mut Vec::new()),
        None => visible_all(catalog, graph, facts, &key.0, &mut Vec::new()),
    })
    .clone()
}

pub(super) fn visible(
    catalog: &Catalog,
    graph: Option<&DepGraph>,
    facts: &CheckFactMap,
    module: &Path,
    name: &str,
    stack: &mut Vec<(PathBuf, String)>,
) -> Vec<Fragment> {
    let key = (module.to_path_buf(), name.to_string());
    if stack.contains(&key) {
        return Vec::new();
    }
    stack.push(key);
    let mut found = catalog.local(module, name);
    if found.is_empty() {
        found.extend(follow(catalog, graph, facts, module, name, stack));
    }
    stack.pop();
    dedup(&mut found);
    found
}

pub(super) fn visible_all(
    catalog: &Catalog,
    graph: Option<&DepGraph>,
    facts: &CheckFactMap,
    module: &Path,
    stack: &mut Vec<PathBuf>,
) -> Vec<Fragment> {
    if stack.iter().any(|seen| seen == module) {
        return Vec::new();
    }
    stack.push(module.to_path_buf());
    let mut found = catalog.local_all(module);
    if let Some(ts) = facts.get_ts_facts(module) {
        let blocked: Vec<String> = ts
            .exported_bindings
            .iter()
            .map(|binding| binding.exported.clone())
            .collect();
        for spec in &ts.star_reexport_specifiers {
            if let Some(next) = module_file(graph, facts, catalog, module, spec, ImportKind::Static)
            {
                found.extend(super::alias::star_fragments(
                    catalog, graph, facts, &next, &blocked, stack,
                ));
            }
        }
        for binding in &ts.exported_bindings {
            found.extend(relay_all(catalog, graph, facts, module, ts, binding));
        }
    }
    stack.pop();
    dedup(&mut found);
    found
}

fn follow(
    catalog: &Catalog,
    graph: Option<&DepGraph>,
    facts: &CheckFactMap,
    module: &Path,
    name: &str,
    stack: &mut Vec<(PathBuf, String)>,
) -> Vec<Fragment> {
    let Some(ts) = facts.get_ts_facts(module) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for binding in &ts.exported_bindings {
        if binding.exported == name {
            found.extend(relay_one(catalog, graph, facts, module, ts, binding, stack));
        }
    }
    let shadowed = name == "default"
        || ts
            .exported_bindings
            .iter()
            .any(|binding| binding.exported == name);
    if !shadowed {
        for spec in &ts.star_reexport_specifiers {
            if let Some(next) = module_file(graph, facts, catalog, module, spec, ImportKind::Static)
            {
                found.extend(visible(catalog, graph, facts, &next, name, stack));
            }
        }
    }
    if found.is_empty() {
        found.extend(source_alias(catalog, graph, facts, module, ts, name, stack));
    }
    found
}

fn relay_all(
    catalog: &Catalog,
    graph: Option<&DepGraph>,
    facts: &CheckFactMap,
    module: &Path,
    ts: &TsFileFacts,
    binding: &ExportedBinding,
) -> Vec<Fragment> {
    if let Some(spec) = &binding.specifier {
        return hop(
            catalog,
            graph,
            facts,
            module,
            spec,
            &binding.local,
            &mut Vec::new(),
        );
    }
    imported_with_kind(ts, &binding.local)
        .map(|(import, kind)| {
            hop_kind(
                catalog,
                graph,
                facts,
                module,
                &import.specifier,
                (&exported_name(import), kind),
                &mut Vec::new(),
            )
        })
        .unwrap_or_default()
}

fn relay_one(
    catalog: &Catalog,
    graph: Option<&DepGraph>,
    facts: &CheckFactMap,
    module: &Path,
    ts: &TsFileFacts,
    binding: &ExportedBinding,
    stack: &mut Vec<(PathBuf, String)>,
) -> Vec<Fragment> {
    if let Some(spec) = &binding.specifier {
        return hop(catalog, graph, facts, module, spec, &binding.local, stack);
    }
    imported_with_kind(ts, &binding.local)
        .map(|(import, kind)| {
            hop_kind(
                catalog,
                graph,
                facts,
                module,
                &import.specifier,
                (&exported_name(import), kind),
                stack,
            )
        })
        .unwrap_or_default()
}

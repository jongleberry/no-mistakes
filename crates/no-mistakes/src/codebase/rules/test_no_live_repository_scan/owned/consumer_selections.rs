use super::route_index::RouteHit;
use super::Consumed;
use crate::codebase::dependencies::extract::ImportKind;
use crate::codebase::dependencies::graph::{DepGraph, TsFactLookup};
use crate::codebase::ts_source::module_facts::arguments::{PathProvenance, RouteKind};
use crate::codebase::ts_source::module_facts::TypeScriptModuleFacts;
use crate::fx::FxHashSet;
use std::path::Path;

pub(super) fn collect(
    context: (&DepGraph, &dyn TsFactLookup),
    consumed: &mut Consumed,
    file: &Path,
    module: &TypeScriptModuleFacts,
    provenance: &PathProvenance,
    route: (&str, ImportKind, &Path),
) -> FxHashSet<u32> {
    let (specifier, kind, target) = route;
    let mut selected = FxHashSet::default();
    let (graph, facts) = context;
    let default_export = ["default".to_owned()];
    for site in provenance.route_sites.iter().filter(|site| {
        site.detail == specifier && super::route_index::site_import_kind(site.kind) == Some(kind)
    }) {
        let names = match site.kind {
            RouteKind::Default if !provenance.dynamic_scope => {
                if graph.file_export_is_node_builtin(target, "default") {
                    &[]
                } else {
                    &default_export[..]
                }
            }
            RouteKind::Namespace if !provenance.dynamic_scope => {
                let Some((names, receiver_calls)) = provenance.namespace_selectors.get(&site.start)
                else {
                    continue;
                };
                if !receiver_calls
                    .iter()
                    .all(|name| graph.file_export_receiver_safe(target, name, facts))
                {
                    continue;
                }
                names
            }
            RouteKind::Dynamic if module.discarded_dynamic_imports.contains(&site.start) => &[],
            RouteKind::Dynamic => {
                let Some(names) = dynamic_names(graph, facts, module, site.start, target) else {
                    continue;
                };
                names
            }
            _ => continue,
        };
        let targets = names
            .iter()
            .map(|name| graph.file_export_binding(target, name))
            .collect::<Option<Vec<_>>>();
        let Some(targets) = targets else {
            continue;
        };
        for (target, symbol) in targets {
            consumed
                .hits
                .push(RouteHit::selected(file, site, target, symbol.to_string()));
        }
        selected.insert(site.start);
    }
    selected
}

fn dynamic_names<'a>(
    graph: &DepGraph,
    facts: &dyn TsFactLookup,
    module: &'a TypeScriptModuleFacts,
    start: u32,
    target: &Path,
) -> Option<&'a [String]> {
    let (_, names, calls) = module
        .dynamic_import_selectors
        .iter()
        .find(|(offset, _, _)| *offset == start)?;
    calls
        .iter()
        .all(|name| graph.file_export_receiver_safe(target, name, facts))
        .then_some(names)
}

use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::dependencies::graph::TsFactLookup;
use no_mistakes_core::codebase::dependencies::graph::{DepGraph, EdgeKind, NodeId};
use no_mistakes_core::codebase::ts_source::facts::TsFileFacts;
use no_mistakes_core::codebase::ts_symbols::ExportKind;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub(super) mod namespace;

#[derive(Default)]
pub(super) struct Consumers {
    pub(super) ambiguous: BTreeSet<PathBuf>,
    pub(super) files: BTreeSet<PathBuf>,
    pub(super) unknown: BTreeSet<(PathBuf, NodeId)>,
    /// The export and its re-exports, which a load of their module exposes.
    pub(super) exposed: BTreeSet<NodeId>,
    /// Importers reaching the export only through type-only references.
    pub(super) typed: BTreeSet<(PathBuf, NodeId)>,
}

impl Consumers {
    /// A type reference is not a runtime use of a value export (function,
    /// const, let, var, enum), but the class, interface or alias type is part
    /// of the production API. An enum is a runtime object whose members cannot
    /// be produced from a type reference, so it follows the value exports. An
    /// export whose kind cannot be determined keeps its type-only importers as
    /// an advisory instead of silently dropping or counting them.
    pub(super) fn settle(
        &mut self,
        kind: &ExportKind,
        is_test: impl Fn(&Path) -> bool,
    ) -> BTreeSet<(PathBuf, NodeId)> {
        let typed = std::mem::take(&mut self.typed);
        match kind {
            ExportKind::Function
            | ExportKind::Const
            | ExportKind::Let
            | ExportKind::Var
            | ExportKind::Enum => BTreeSet::new(),
            ExportKind::Class | ExportKind::TypeAlias | ExportKind::Interface => {
                self.files.extend(typed.into_iter().map(|(file, _)| file));
                BTreeSet::new()
            }
            ExportKind::Default | ExportKind::ReExport { .. } => {
                // Test files are never production consumers, so their type
                // references only need to count as test use of the export.
                let (tests, production): (BTreeSet<_>, BTreeSet<_>) =
                    typed.into_iter().partition(|(file, _)| is_test(file));
                self.files.extend(tests.into_iter().map(|(file, _)| file));
                production
            }
        }
    }
}

mod walk;
pub(super) use walk::consumers;

/// Unbounded unknown targets can hide a production consumer of any export.
#[derive(Default)]
pub(super) struct Incomplete {
    pub(super) rows: Vec<(PathBuf, usize, String)>,
    // Only unresolved modules, never a missing export from a resolved file.
    pub(super) modules: std::collections::BTreeMap<usize, String>,
}

pub(super) fn incomplete_sources(graph: &DepGraph, facts: &CheckFactMap) -> Incomplete {
    if let Some(observer) = no_mistakes_core::diagnostics::current() {
        observer.increment("production_exports.incomplete_scans", 1);
    }
    let mut gaps = Incomplete::default();
    let incomplete = &mut gaps.rows;
    for file in facts.graph_file_universe() {
        if !no_mistakes_core::codebase::dependencies::extract::is_indexable(file) {
            continue;
        }
        let Some(ts) = facts.get_ts_facts(file) else {
            incomplete.push((
                file.clone(),
                1,
                "missing prepared importer facts".to_owned(),
            ));
            continue;
        };
        if ts.parse_error.is_some() || ts.operational_error.is_some() || ts.symbols.is_none() {
            incomplete.push((
                file.clone(),
                1,
                "importer exports or imports could not be analyzed".to_owned(),
            ));
            continue;
        }
        super::selector_gaps::push_binding_gaps(file, ts, incomplete);
        for import in ts.imports.iter().filter(|import| {
            import.computed
                && !(ts.module_bindings.is_some()
                    && import.kind
                        == no_mistakes_core::codebase::dependencies::extract::ImportKind::Dynamic)
        }) {
            incomplete.push((
                file.clone(),
                import.line as usize,
                "Runtime-resolved import target; exports reached through it are unknown".to_owned(),
            ));
        }
        push_module_selector_gaps(file, ts, graph, incomplete, &mut gaps.modules);
    }
    let globs = graph.unknown_glob_loads().iter();
    incomplete.extend(globs.map(|(file, line, reason)| (file.clone(), *line, (*reason).into())));
    gaps
}

fn push_module_selector_gaps(
    file: &Path,
    ts: &TsFileFacts,
    graph: &DepGraph,
    incomplete: &mut Vec<(PathBuf, usize, String)>,
    modules: &mut std::collections::BTreeMap<usize, String>,
) {
    let Some(edges) = graph.dependencies_of_node(&NodeId::file(file)) else {
        return;
    };
    let mut seen = BTreeSet::new();
    for (target, kind) in edges {
        if *kind != EdgeKind::SymbolImportUnknown {
            continue;
        }
        let NodeId::Module(module) = target else {
            continue;
        };
        let resolved_symbol = module
            .rsplit_once('#')
            .filter(|(path, _)| Path::new(path).is_absolute());
        let sites = graph.unknown_selector_sites(file, target);
        if !sites.is_empty() {
            for site in sites {
                if resolved_symbol.is_none() {
                    if let Some(message) =
                        super::selector_gaps::computed_import_gap(ts, site.line, &site.specifier)
                    {
                        if seen.insert((site.line, message.clone())) {
                            incomplete.push((file.to_path_buf(), site.line, message));
                        }
                        continue;
                    }
                }
                let detail = resolved_symbol.map_or_else(
                    || format!("unresolved module selector `{}`", site.specifier),
                    |(_, symbol)| format!("unresolved symbol `{symbol}` from `{}`", site.specifier),
                );
                let message = format!("{detail} prevents complete per-symbol analysis");
                if seen.insert((site.line, message.clone())) {
                    if resolved_symbol.is_none() {
                        modules.insert(incomplete.len(), site.specifier.clone());
                    }
                    incomplete.push((file.to_path_buf(), site.line, message));
                }
            }
            continue;
        }
        let (line, message) = super::selector_gaps::module_gap_message(ts, module);
        if seen.insert((line, message.clone())) {
            if resolved_symbol.is_none() && !message.starts_with("computed ") {
                modules.insert(incomplete.len(), module.to_string());
            }
            incomplete.push((file.to_path_buf(), line, message));
        }
    }
}

#[cfg(test)]
mod tests;

// A computed load in this importer could resolve to the same barrel. Leave
// receiver calls broad too, since the callee can read siblings through this.
fn lazy_barrel_names(
    facts: &crate::codebase::ts_source::facts::TsFileFacts,
    start: u32,
) -> Option<&[String]> {
    let module = facts.module_bindings.as_ref()?;
    if facts.imports.iter().any(|import| import.computed)
        || !module.folded_dynamic_imports.is_empty()
        || !facts.namespaces.import_meta_globs.is_empty()
        // A second, unresolved Vitest load could read the whole namespace.
        || vitest_import_calls(facts)
            .iter()
            .any(|call| call.computed || call.receiver != VitestReceiver::Direct)
    {
        return None;
    }
    let (_, names, calls) = module
        .dynamic_import_selectors
        .iter()
        .find(|(offset, _, _)| *offset == start)?;
    (calls.is_empty() && !names.is_empty()).then_some(names)
}

fn collect_lazy_barrel(
    inputs: &ExportEdgeInputs<'_>,
    facts: &crate::codebase::ts_source::facts::TsFileFacts,
    start: u32,
    target: &Path,
    exports: &FxHashSet<NodeId>,
    edges: &mut Vec<Edge>,
    sites: &mut SelectorImportSites,
) -> bool {
    let Some(names) = lazy_barrel_names(facts, start) else {
        return false;
    };
    // Promise resolution can invoke a callable export before destructuring.
    if exports.contains(&NodeId::symbol_in(inputs.interner, target, "then")) {
        return false;
    }
    let importer = FileNode::new(inputs.interner.intern_path(inputs.path));
    for name in names {
        let symbol = NodeId::symbol_in(inputs.interner, target, name);
        if !exports.contains(&symbol) {
            return false;
        }
        edges.push((
            NodeId::File(importer.clone()),
            symbol,
            EdgeKind::SymbolImport,
        ));
    }
    sites
        .named_dynamic_imports
        .insert((importer, FileNode::new(inputs.interner.intern_path(target))));
    true
}

impl DepGraph {
    fn narrows_barrel_consumer(
        &self,
        kind: EdgeKind,
        incoming: barrel_import_edge::Reachability,
        reach: barrel_import_edge::Reachability,
        neighbor: &NodeId,
        target: &FileNode,
    ) -> bool {
        use barrel_import_edge::Reachability;
        match kind {
            EdgeKind::DynamicImport | EdgeKind::ConditionalDynamicImport => {
                // A test registers callbacks at load time. Check the path
                // before entering that importer: its own initializer cannot
                // make a sibling export observable. Keep upstream effects.
                let NodeId::File(importer) = neighbor else {
                    return false;
                };
                reach != Reachability::LoadEffect
                    && matches!(incoming, Reachability::Dependency | Reachability::EagerDependency)
                    && self
                        .selector_import_sites
                        .named_dynamic_imports
                        .contains(&(importer.clone(), target.clone()))
            }
            EdgeKind::ReactRender => reach != Reachability::LoadEffect,
            _ => selects_barrel_exports(kind),
        }
    }
}

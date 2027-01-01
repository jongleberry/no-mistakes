// A computed load in this importer could resolve to the same barrel. Leave
// receiver calls broad too, since the callee can read siblings through this.
fn lazy_barrel_names(
    facts: &crate::codebase::ts_source::facts::TsFileFacts,
    start: u32,
) -> Option<&[String]> {
    let module = facts.module_bindings.as_ref()?;
    if facts.imports.iter().any(|import| import.computed)
        || !module.folded_dynamic_imports.is_empty()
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
        reach: barrel_import_edge::Reachability,
        neighbor: &NodeId,
        target: &FileNode,
    ) -> bool {
        use barrel_import_edge::Reachability;
        match kind {
            EdgeKind::DynamicImport | EdgeKind::ConditionalDynamicImport => {
                // Loading even an unrelated name can run sibling initializers.
                let NodeId::File(importer) = neighbor else {
                    return false;
                };
                reach == Reachability::Dependency
                    && self.selector_import_sites.inert_modules.is_some()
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

/// Source evidence attached to a canonical unknown selector relationship.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct SelectorImportSite {
    pub line: usize,
    pub specifier: String,
    pub reason: &'static str,
}

#[derive(Default)]
struct SelectorImportSites {
    // Erased plain imports and namespace type members may have only a
    // runtime file import. Keep their actual selector resolution.
    type_targets: FxHashMap<PathBuf, FxHashMap<String, PathBuf>>,
    unknown_sites: FxHashMap<(PathBuf, NodeId), Vec<SelectorImportSite>>,
    unknown_symbol_targets: FxHashSet<(FileNode, FileNode)>,
    side_effect_imports: FxHashSet<(FileNode, FileNode)>,
    named_dynamic_imports: FxHashSet<(FileNode, FileNode)>,
    vitest_initialization: VitestInitialization,
    star_reexport_relays: FxHashSet<(FileNode, FileNode)>,
    star_intermediate_relays: FxHashSet<(FileNode, NodeId)>,
    pure_barrel_files: Option<FxHashSet<FileNode>>,
    inert_modules: Option<FxHashSet<FileNode>>,
    /// Edges from `collect_module_read_edges`, for traversals that leave them out.
    module_read_edges: FxHashSet<Edge>,
    /// Symbol-to-file edges supported only by a bare import.
    bare_import_edges: FxHashSet<Edge>,
    glob_loads: GlobLoads,
}

impl SelectorImportSites {
    fn extend(&mut self, other: Self) {
        self.type_targets.extend(other.type_targets);
        self.module_read_edges.extend(other.module_read_edges);
        self.bare_import_edges.extend(other.bare_import_edges);
        self.glob_loads.extend(other.glob_loads);
        self.unknown_sites.extend(other.unknown_sites);
        self.unknown_symbol_targets
            .extend(other.unknown_symbol_targets);
        self.side_effect_imports.extend(other.side_effect_imports);
        self.named_dynamic_imports
            .extend(other.named_dynamic_imports);
        self.star_reexport_relays.extend(other.star_reexport_relays);
        self.star_intermediate_relays
            .extend(other.star_intermediate_relays);
        if let Some(other_barrels) = other.pure_barrel_files {
            self.pure_barrel_files
                .get_or_insert_with(fx_set)
                .extend(other_barrels);
        }
    }

    fn extend_star_provenance(&mut self, provenance: StarReexportProvenance) {
        self.star_reexport_relays.extend(provenance.relays);
        self.star_intermediate_relays
            .extend(provenance.intermediates);
    }
}

impl DepGraph {
    pub fn type_selector_target(&self, importer: &Path, source: &str) -> Option<&Path> {
        self.selector_import_sites
            .type_targets
            .get(importer)
            .and_then(|targets| targets.get(source))
            .map(PathBuf::as_path)
            .or_else(|| self.resolved_import_file_for_kind(importer, source, ImportKind::Type))
    }

    pub fn unknown_selector_sites(
        &self,
        importer: &Path,
        target: &NodeId,
    ) -> &[SelectorImportSite] {
        self.selector_import_sites
            .unknown_sites
            .get(&(importer.to_path_buf(), target.clone()))
            .map(Vec::as_slice)
            .unwrap_or_default()
    }

    pub(crate) fn unknown_symbol_targets(&self) -> &FxHashSet<(FileNode, FileNode)> {
        &self.selector_import_sites.unknown_symbol_targets
    }

    pub(crate) fn side_effect_imports(&self) -> &FxHashSet<(FileNode, FileNode)> {
        &self.selector_import_sites.side_effect_imports
    }

    pub(crate) fn star_reexport_relays(&self) -> &FxHashSet<(FileNode, FileNode)> {
        &self.selector_import_sites.star_reexport_relays
    }

    pub(crate) fn star_intermediate_relays(&self) -> &FxHashSet<(FileNode, NodeId)> {
        &self.selector_import_sites.star_intermediate_relays
    }

    pub(crate) fn pure_barrel_files(&self) -> Option<&FxHashSet<FileNode>> {
        self.selector_import_sites.pure_barrel_files.as_ref()
    }
}

fn push_selector_site(
    inputs: &ExportEdgeInputs<'_>,
    target: NodeId,
    site: SelectorImportSite,
    sites: &mut SelectorImportSites,
) {
    sites
        .unknown_sites
        .entry((inputs.path.to_path_buf(), target))
        .or_default()
        .push(site);
}

fn relay_selector_site_index(
    inputs: &ExportEdgeInputs<'_>,
) -> FxHashMap<String, Vec<SelectorImportSite>> {
    let mut imports = fx_map();
    for import in &inputs.symbols.imports {
        imports.entry(import.local.as_str()).or_insert(import);
    }
    let mut sites: FxHashMap<String, Vec<SelectorImportSite>> = fx_map();
    for export in &inputs.symbols.exports {
        let (source, line) = if let ExportKind::ReExport { source, .. } = &export.kind {
            (source, export.line)
        } else {
            let local = export_local_name(export);
            let Some(import) = imports.get(local.as_str()) else {
                continue;
            };
            (&import.source, import.line)
        };
        sites
            .entry(export_symbol_name(export))
            .or_default()
            .push(SelectorImportSite {
                line: line.max(1) as usize,
                specifier: source.clone(),
                reason: "unresolved re-export selector",
            });
    }
    sites
}

fn collect_selector_relay_edges(
    inputs: ExportEdgeInputs<'_>,
    relay_edges: Vec<Edge>,
    exported: &ExportedSymbols,
    edges: &mut Vec<Edge>,
    sites: &mut SelectorImportSites,
) {
    let relay_sites = relay_selector_site_index(&inputs);
    for (from, to, relay_kind) in relay_edges {
        let NodeId::Symbol {
            symbol: export_name,
            ..
        } = &from
        else {
            continue;
        };
        if let NodeId::Symbol { file, symbol, .. } = &to {
            // Each relay edge already says whether its own export (or star) is
            // type-only; a type-only `export type *` must not retag value relays.
            let type_only = matches!(
                relay_kind,
                EdgeKind::TypeImport | EdgeKind::WorkspaceTypeImport
            ) || relays_only_a_type(inputs.symbols, export_name, symbol);
            if !exported.contains(&to, type_only) {
                for site in relay_sites
                    .get(export_name.as_ref())
                    .into_iter()
                    .flatten()
                    .cloned()
                {
                    selector_unknown_symbol(&inputs, file.as_ref(), symbol, site, edges, sites);
                }
            }
            let kind = if type_only {
                EdgeKind::SymbolTypeReexport
            } else {
                EdgeKind::SymbolReexport
            };
            edges.push((from, to, kind));
        } else if matches!(to, NodeId::File(_)) {
            for mut site in relay_sites
                .get(export_name.as_ref())
                .into_iter()
                .flatten()
                .cloned()
            {
                site.reason = "namespace re-export selector";
                push_selector_site(&inputs, to.clone(), site, sites);
            }
            edges.push((
                NodeId::file_in(inputs.interner, inputs.path),
                to,
                EdgeKind::SymbolImportUnknown,
            ));
        }
    }
}

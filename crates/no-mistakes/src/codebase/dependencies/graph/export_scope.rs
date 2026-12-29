#[doc(hidden)]
pub struct ExportScope {
    readers: Arc<crate::fx::PathSet>,
    workspace: Arc<crate::codebase::workspace_resolution::IndexedWorkspaceMap>,
    tsconfig: TsConfig,
    catalog: Arc<TsConfigCatalog>,
}

pub(crate) struct ExportProjection {
    scope: Arc<ExportScope>,
    files: GraphFiles,
}

impl PreparedGraphConfig {
    #[doc(hidden)]
    pub fn scope_export_reads(
        &self,
        plan: GraphBuildPlan,
        tsconfig: &TsConfig,
        check: &mut crate::codebase::check_facts::CheckFactPlan,
    ) {
        let Some(readers) = self
            .options
            .as_ref()
            .and_then(|o| o.export_readers.as_ref())
        else {
            return;
        };
        let Some(catalog) = &check.query_annotation_catalog else {
            return;
        };
        let base = SuppliedFactPolicy::ScopedExports
            .fact_demand(plan)
            .ts_fact_plan();
        if plan.value_import_selectors
            && !plan.calls
            && !base.function_calls
            && !base.symbol_references
            && !base.needs_value_flow()
            && !check.graph.function_calls
            && !check.graph.symbol_references
            && !check.graph.needs_value_flow()
        {
            check.export_scope = Some(Arc::new(ExportScope {
                readers: readers.clone(),
                workspace: self.workspace.clone(),
                tsconfig: tsconfig.clone(),
                catalog: catalog.clone(),
            }));
        }
    }
}

impl SuppliedFactPolicy {
    fn fact_demand(self, mut plan: GraphBuildPlan) -> GraphBuildPlan {
        if matches!(self, Self::ScopedExports) {
            plan.value_import_selectors = false;
        }
        plan
    }
}

impl ExportScope {
    pub(crate) fn matches(&self, mut plan: TsFactPlan) -> bool {
        self.reduce(&mut plan);
        !plan.needs_value_flow()
    }

    pub(crate) fn reduce(&self, plan: &mut TsFactPlan) {
        plan.function_calls = false;
        plan.symbol_references = false;
        plan.value_flow = false;
    }

    pub(crate) fn project(
        self: &Arc<Self>,
        files: &[PathBuf],
        session: &crate::codebase::analysis_session::AnalysisSession,
        mut collect: impl FnMut(&[PathBuf], &dyn ImportResolution, &GraphFiles) -> Vec<PathBuf>,
    ) -> Arc<ExportProjection> {
        let files = GraphFiles::from_files(files.to_vec());
        let resolver = GraphImportResolver::new(
            &self.tsconfig,
            Some(&self.catalog),
            &files,
            None,
            None,
            session,
        );
        let resolver = WorkspaceFallbackResolver::new(&resolver, &self.workspace, &files);
        let mut wave: Vec<_> = files
            .indexable()
            .iter()
            .filter(|p| self.readers.contains(*p))
            .cloned()
            .collect();
        let mut seen: FxHashSet<_> = wave.iter().cloned().collect();
        while !wave.is_empty() {
            wave = collect(&wave, &resolver, &files);
            wave.retain(|p| is_indexable(p) && seen.insert(p.clone()));
        }
        session.record_work("check.export_read_files", seen.len() as u64);
        Arc::new(ExportProjection {
            scope: self.clone(),
            files,
        })
    }
}

impl crate::codebase::check_facts::CheckFactMap {
    pub(crate) fn global_demand(&self, mut plan: GraphBuildPlan) -> GraphBuildPlan {
        if self.export_projection.is_some() && !plan.calls {
            plan.value_import_selectors = false;
        }
        plan
    }
}

impl ExportProjection {
    fn validate(
        &self,
        prepared: &PreparedGraphConfig,
        plan: GraphBuildPlan,
        files: &[PathBuf],
        catalog: &TsConfigCatalog,
    ) -> Result<()> {
        anyhow::ensure!(
            // A partial check can drop correspondence and keep only import edges.
            (plan.value_import_selectors || plan.is_lazy_import_plan())
                && !plan.calls
                && prepared
                    .options
                    .as_ref()
                    .and_then(|o| o.export_readers.as_ref())
                    .is_some_and(|r| Arc::ptr_eq(r, &self.scope.readers))
                && std::ptr::eq(catalog, self.scope.catalog.as_ref())
                && self.files.matches_visible(files),
            "export read projection does not match the prepared graph"
        );
        Ok(())
    }
}

// Cover every hop followed by export resolution, including named imports
// exported under aliases, namespace barrels, star cycles and require bindings.
pub(crate) fn export_targets(
    f: &TsFileFacts,
    path: &Path,
    resolver: &dyn ImportResolution,
    files: &GraphFiles,
) -> Vec<PathBuf> {
    let sources = f
        .imported_bindings
        .iter()
        .map(|b| &b.specifier)
        .chain(
            f.exported_bindings
                .iter()
                .filter_map(|b| b.specifier.as_ref()),
        )
        .chain(&f.star_reexport_specifiers);
    sources
        .map(|s| resolver.resolve(s, path))
        .chain(
            f.value_flow
                .commonjs_imported_bindings
                .iter()
                .map(|b| resolver.resolve_for_load(&b.specifier, path, ImportKind::Require)),
        )
        .flatten()
        .filter_map(|p| files.visible_path(&p).map(Path::to_path_buf))
        .collect()
}

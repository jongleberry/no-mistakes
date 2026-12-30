use super::{build_graph, for_target, shared_diagnostics, ReversePrepared, Target};
use crate::codebase::dependencies::graph::{DepGraph, GlobMatchInputs, GraphFiles};
use crate::codebase::ts_source::facts::{TsFactMap, TsFactPlan};
use crate::fx::{FxHashMap, FxHashSet};
use std::path::{Path, PathBuf};

/// Ordinary query projections owned by an aggregate request. Runner catalogs
/// and explicitly promoted sibling targets have different public semantics.
pub struct OrdinaryCallSitesPlan {
    targets: Vec<Target>,
    catalog: ReversePrepared,
    projections: Vec<(usize, GraphFiles)>,
    projection_by_target: FxHashMap<PathBuf, usize>,
}

pub struct OrdinaryCallSites {
    projections: Vec<OrdinaryCallSitesProjection>,
    projection_by_target: FxHashMap<PathBuf, usize>,
    diagnostics_by_target: FxHashMap<PathBuf, std::sync::Arc<super::super::QueryDiagnostics>>,
}

pub struct OrdinaryCallSitesProjection {
    pub files: GraphFiles,
    pub graph: std::sync::Arc<DepGraph>,
    /// The request facts with the skipped files this projection admitted.
    pub facts: Option<std::sync::Arc<TsFactMap>>,
}

impl OrdinaryCallSitesPlan {
    pub fn new(
        files: &[PathBuf],
        root: &Path,
        tsconfig: Option<&Path>,
        config: Option<&Path>,
        session: std::sync::Arc<crate::codebase::analysis_session::AnalysisSession>,
    ) -> anyhow::Result<Self> {
        let targets = super::super::super::shared::resolve_targets_with_session(
            files,
            Some(root),
            tsconfig,
            config,
            session,
        )?;
        let catalog = targets[0].prepare_reverse_base()?;
        let mut by_universe = FxHashMap::default();
        let mut projection_by_target = FxHashMap::default();
        let mut projections = Vec::new();
        for (target_index, target) in targets.iter().enumerate() {
            let extra = (!catalog.graph_files.contains_visible(&target.abs_file))
                .then(|| target.abs_file.clone());
            let projection = *by_universe.entry(extra.clone()).or_insert_with(|| {
                let mut files = catalog
                    .graph_files
                    .visible_subset(catalog.graph_files.all().to_vec());
                if let Some(extra) = &extra {
                    files.add_explicit_root(extra);
                }
                let index = projections.len();
                projections.push((target_index, files));
                index
            });
            projection_by_target.insert(target.abs_file.clone(), projection);
        }
        Ok(Self {
            targets,
            catalog,
            projections,
            projection_by_target,
        })
    }

    pub fn files(&self) -> Vec<PathBuf> {
        let mut files = self
            .projections
            .iter()
            .flat_map(|(_, files)| files.indexable().iter().cloned())
            .collect::<FxHashSet<_>>()
            .into_iter()
            .collect::<Vec<_>>();
        files.sort();
        files
    }

    pub fn materialize(
        self,
        facts: &TsFactMap,
        reuse: Option<(
            &GraphFiles,
            &crate::codebase::ts_resolver::TsConfigCatalog,
            std::sync::Arc<DepGraph>,
        )>,
    ) -> anyhow::Result<OrdinaryCallSites> {
        let projections = self
            .projections
            .into_iter()
            .map(|(target, mut files)| {
                let owner = &self.targets[target];
                let mut plan = TsFactPlan::imports_and_symbols();
                plan.include(super::fact_plan());
                let admission = owner.admit_skipped_imports(
                    &mut files,
                    &self.catalog.tsconfig_catalog,
                    &self.catalog.workspace,
                    facts,
                    plan,
                )?;
                let mut extended = admission.admitted.map(|admitted| {
                    let mut all = facts.clone();
                    all.extend(admitted);
                    all
                });
                let expansion = super::expand_ordinary_components(
                    owner, &self.catalog.tsconfig_catalog, &files, &self.catalog.workspace,
                    extended.as_ref().unwrap_or(facts), plan,
                );
                if !expansion.extra.is_empty() || !expansion.gaps.is_empty() {
                    let all = extended.get_or_insert_with(|| facts.clone());
                    all.extend(expansion.extra);
                    crate::codebase::ts_source::facts::collect::components::record_expansion_gaps(all, expansion.gaps);
                }
                let extended = extended.map(std::sync::Arc::new);
                let facts = extended.as_deref().unwrap_or(facts);
                // Call resolution depends on the universe, each importing file's
                // selected config, and the request-shared workspace/facts. A
                // broader runner catalog is reusable only when those agree.
                let shared = reuse.as_ref().filter(|(shared_files, catalog, _)| {
                    files.all() == shared_files.all()
                        && files.indexable() == shared_files.indexable()
                        && files.iter_visible().eq(shared_files.iter_visible())
                        && files.indexable().iter().all(|path| {
                            self.catalog.tsconfig_catalog.config_for(path)
                                == catalog.config_for(path)
                        })
                });
                let graph = if let Some((_, _, graph)) = shared {
                    self.targets[target].session.record_work("graph.reuses", 1);
                    graph.clone()
                } else {
                    std::sync::Arc::new(build_graph(
                        &self.targets[target],
                        &files,
                        &self.catalog.tsconfig_catalog,
                        self.catalog.workspace.clone(),
                        facts,
                    )?)
                };
                let mut gaps = shared_diagnostics(&self.targets[target], &files, facts);
                gaps.record_build_output_imports_skipped(admission.omitted_build_output_imports);
                Ok((
                    OrdinaryCallSitesProjection {
                        files,
                        graph,
                        facts: extended,
                    },
                    gaps,
                ))
            })
            .collect::<anyhow::Result<Vec<_>>>()?;
        let (projections, gaps): (Vec<_>, Vec<_>) = projections.into_iter().unzip();
        // A computed load may name one target and not another of the same universe.
        let diagnostics_by_target = self
            .targets
            .iter()
            .map(|target| {
                let index = self.projection_by_target[&target.abs_file];
                let projection = &projections[index];
                let projection_facts = projection.facts.as_deref().unwrap_or(facts);
                let catalog = &self.catalog.tsconfig_catalog;
                let inputs = GlobMatchInputs::new(
                    &target.root,
                    catalog.config_for(&target.abs_file),
                    Some(catalog),
                    &projection.files,
                );
                let diagnostics = for_target(&gaps[index], target, &inputs, projection_facts);
                (target.abs_file.clone(), diagnostics)
            })
            .collect();
        Ok(OrdinaryCallSites {
            projections,
            projection_by_target: self.projection_by_target,
            diagnostics_by_target,
        })
    }
}

impl OrdinaryCallSites {
    pub fn projection_for(&self, file: &Path) -> Option<&OrdinaryCallSitesProjection> {
        let index = self.projection_by_target.get(file)?;
        self.projections.get(*index)
    }

    pub fn diagnostics_for(
        &self,
        file: &Path,
    ) -> Option<&std::sync::Arc<super::super::QueryDiagnostics>> {
        self.diagnostics_by_target.get(file)
    }
}

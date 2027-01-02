use super::{
    AssertionCallSites, CallExecution, CallPrerequisites, CallableExportResolutions,
    ClassDeclaration, Edge, EdgeMap, EdgeMaps, GraphEdgeBuildInputs, GraphFactDiagnostics,
    GraphFiles, OpaqueExternalMembers, ParsedImports, ResolvedCallSite, ResourceEdgeDetails,
    ResourceGraphDiagnostic, SelectorImportSites, TsFactContext, TsFactLookup, TsFactMap,
    TsFactPlan,
};
#[path = "playwright_requests.rs"]
mod playwright_requests;
pub(super) use playwright_requests::project_local_facts;
pub(crate) use playwright_requests::{
    load_playwright_projects_for_server, resolved_playwright_route_refs,
};
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::ts_resolver::ImportResolution;
use crate::codebase::ts_source::SourceStore;
use crate::fx::{FxHashMap, FxHashSet};
use std::path::PathBuf;

#[derive(Default)]
pub(super) struct EdgeBuildState {
    pub(super) supplemental_references: FxHashSet<Edge>,
    pub(super) test_plan_queue_edges: FxHashSet<Edge>,
    pub(super) forward: EdgeMap,
    pub(super) selector_import_sites: SelectorImportSites,
    pub(super) resource_edge_details: ResourceEdgeDetails,
    pub(super) resource_diagnostics: Vec<ResourceGraphDiagnostic>,
    pub(super) playwright_navigations: crate::codebase::playwright_hooks::PlaywrightNavigations,
    pub(super) module_files: FxHashMap<String, FxHashSet<PathBuf>>,
    pub(super) callable_export_resolutions: CallableExportResolutions,
    pub(super) resolved_call_sites: Vec<ResolvedCallSite>,
    pub(super) assertion_call_sites: AssertionCallSites,
    pub(super) opaque_external_members: FxHashMap<PathBuf, OpaqueExternalMembers>,
    pub(super) call_prerequisites: CallPrerequisites,
    pub(super) call_execution: CallExecution,
    pub(super) class_declarations: Vec<ClassDeclaration>,
}

impl EdgeBuildState {
    pub(super) fn as_maps(&mut self) -> EdgeMaps<'_> {
        EdgeMaps {
            supplemental_references: &mut self.supplemental_references,
            test_plan_queue_edges: &mut self.test_plan_queue_edges,
            forward: &mut self.forward,
            resource_edge_details: &mut self.resource_edge_details,
            selector_import_sites: &mut self.selector_import_sites,
            resource_diagnostics: &mut self.resource_diagnostics,
            playwright_navigations: &mut self.playwright_navigations,
            callable_export_resolutions: &mut self.callable_export_resolutions,
            module_files: &mut self.module_files,
            resolved_call_sites: &mut self.resolved_call_sites,
            assertion_call_sites: &mut self.assertion_call_sites,
            call_execution: &mut self.call_execution,
            opaque_external_members: &mut self.opaque_external_members,
            call_prerequisites: &mut self.call_prerequisites,
            class_declarations: &mut self.class_declarations,
        }
    }
}

pub(super) fn expand_missing_components(
    graph_files: &GraphFiles,
    facts: Option<&dyn TsFactLookup>,
    resolver: &dyn ImportResolution,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    session: &AnalysisSession,
    demand: (TsFactPlan, &TsFactContext, &SourceStore),
    sveltekit: Option<(&std::path::Path, &crate::codebase::ts_source::VisiblePathSnapshot)>,
) -> (Option<TsFactMap>, Vec<(PathBuf, String)>) {
    let (fact_plan, fact_context, edge_sources) = demand;
    let Some(lookup) = facts.filter(|_| fact_plan.needs_import_facts() || fact_plan.symbols) else {
        return (None, Vec::new());
    };
    let kit_seeds = if let Some((root, snapshot)) = sveltekit {
        crate::playwright::sveltekit::component_route_seeds_for_snapshot(
            root,
            graph_files.all(),
            snapshot,
        )
    } else {
        Vec::new()
    };
    let mut combined;
    let seed_paths = if kit_seeds.is_empty() {
        graph_files.indexable()
    } else {
        combined = graph_files.indexable().to_vec();
        combined.extend(kit_seeds);
        &combined
    };
    use crate::codebase::ts_source::facts::collect::components::{
        expand_missing_with_resolver, ExpandMissingRequest,
    };
    let expansion = expand_missing_with_resolver(ExpandMissingRequest {
        seed_paths,
        lookup,
        resolver,
        workspace,
        visible: graph_files,
        session,
        plan: fact_plan,
        context: fact_context,
        sources: edge_sources,
    });
    (
        (!expansion.extra.is_empty()).then_some(expansion.extra),
        expansion.gaps,
    )
}

pub(super) fn record_missing_angular_resources(
    graph_files: &GraphFiles,
    parsed_imports: &ParsedImports<'_>,
    fact_diagnostics: &mut GraphFactDiagnostics,
) {
    for (path, facts, _) in parsed_imports {
        for (relative, target) in
            graph_files.angular_resource_targets(path, &facts.angular_resources)
        {
            if target.is_none() {
                fact_diagnostics
                    .component_resource_gaps
                    .entry(path.to_path_buf())
                    .or_insert_with(|| GraphFiles::missing_angular_resource_message(relative));
            }
        }
    }
}

impl super::DepGraph {
    pub fn component_scripts(&self) -> impl Iterator<Item = (&PathBuf, &Vec<PathBuf>)> {
        self.component_scripts
            .iter()
            .map(|(owner, scripts)| (owner, &scripts.resolved))
    }
    pub fn scripts_for_component(&self, path: &std::path::Path) -> &[PathBuf] {
        self.component_scripts
            .get(path)
            .map_or(&[], |s| s.resolved.as_slice())
    }

    pub fn has_component_inputs(&self) -> bool {
        !self.component_scripts.is_empty() || !self.component_resource_gaps.is_empty()
    }
    /// A recovered program can supply real imports without proving completeness.
    pub fn script_parse_errors(&self) -> Vec<(&std::path::Path, &str)> {
        let mut errors: Vec<_> = self
            .parse_errors()
            .filter(|(p, _)| {
                super::is_indexable(p)
                    || crate::codebase::ts_source::facts::collect::components::is_component(p)
            })
            .filter_map(|(p, e)| Some((p, no_mistakes_ts_facts::syntax_error::unlocated(e)?)))
            .collect();
        errors.sort_unstable();
        errors
    }

    /// Component markup, component script and Angular resource gaps kept out of parse_errors.
    pub fn component_resource_gaps(&self) -> Vec<(&std::path::Path, &str)> {
        let mut gaps: Vec<_> = self
            .component_resource_gaps
            .iter()
            .map(|(p, g)| (p.as_path(), g.as_str()))
            .collect();
        for (owner, scripts) in &self.component_scripts {
            for (_, reason) in &scripts.missing {
                gaps.push((owner.as_path(), reason.as_str()));
            }
        }
        gaps.sort_unstable();
        gaps
    }
}

include!("scripts.rs");
include!("shells.rs");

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
) -> (Option<TsFactMap>, Vec<(PathBuf, String)>) {
    let (fact_plan, fact_context, edge_sources) = demand;
    let Some(lookup) = facts.filter(|_| fact_plan.needs_import_facts() || fact_plan.symbols) else {
        return (None, Vec::new());
    };
    use crate::codebase::ts_source::facts::collect::components::{
        expand_missing_with_resolver, ExpandMissingRequest,
    };
    let expansion = expand_missing_with_resolver(ExpandMissingRequest {
        seed_paths: graph_files.indexable(),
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

// Project once before file edges, symbol edges and diagnostics consume launches.
// Clone only the files that actually launch through a verified local tag.
pub(super) fn local_shells(
    paths: &[PathBuf],
    facts: &dyn TsFactLookup,
    resolver: &dyn ImportResolution,
) -> Option<TsFactMap> {
    use rayon::prelude::*;
    let entries: Vec<_> = paths.par_iter().filter_map(|path| {
        let file = facts.get_ts_facts(path)?;
        let mut projected = None;
        for pending in &file.pending_shells {
            if shell_export(path, pending, facts, resolver) {
                let output = projected.get_or_insert_with(|| file.clone());
                output.process_spawns.extend_from_slice(&pending.edges);
                output.process_spawn_gaps.extend_from_slice(&pending.gaps);
            }
        }
        projected.map(|file| (path.clone(), file))
    }).collect();
    (!entries.is_empty()).then(|| TsFactMap::from_iter_with_plan(entries, TsFactPlan::default()))
}

fn shell_export(
    path: &std::path::Path,
    pending: &crate::codebase::ts_process_spawn::PendingShell,
    facts: &dyn TsFactLookup,
    resolver: &dyn ImportResolution,
) -> bool {
    let mut target = resolver.resolve(&pending.source, path);
    let mut name = pending.name.as_str();
    let mut seen = FxHashSet::default();
    while let Some(file) = target {
        if !seen.insert((file.clone(), name)) { break; }
        let Some(module) = facts.get_ts_facts(&file).filter(|f| f.parse_error.is_none()) else { break };
        let Some((source, imported)) = module.runtime_reexport(name) else { break };
        name = imported;
        if !source.starts_with('.') { return source == "bun" && name == "$"; }
        target = resolver.resolve(source, &file);
    }
    false
}

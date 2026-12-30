use super::{
    AssertionCallSites, CallExecution, CallPrerequisites, ClassDeclaration, Edge, EdgeMap,
    EdgeMaps, ExportedCallableResolution, GraphFactDiagnostics, GraphFiles, OpaqueExternalMembers,
    ParsedImports, ResolvedCallSite, ResourceEdgeDetails, ResourceGraphDiagnostic,
    SelectorImportSites, TsFactContext, TsFactLookup, TsFactMap, TsFactPlan,
};
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::ts_resolver::ImportResolution;
use crate::codebase::ts_source::SourceStore;
use crate::fx::{FxHashMap, FxHashSet};
use std::path::PathBuf;

#[derive(Default)]
pub(super) struct EdgeBuildState {
    pub(super) supplemental_references: FxHashSet<Edge>,
    pub(super) forward: EdgeMap,
    pub(super) selector_import_sites: SelectorImportSites,
    pub(super) resource_edge_details: ResourceEdgeDetails,
    pub(super) resource_diagnostics: Vec<ResourceGraphDiagnostic>,
    pub(super) playwright_navigations: crate::codebase::playwright_hooks::PlaywrightNavigations,
    pub(super) module_files: FxHashMap<String, FxHashSet<PathBuf>>,
    pub(super) callable_export_resolutions:
        FxHashMap<(PathBuf, String), ExportedCallableResolution>,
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
        self.component_scripts.iter()
    }
    pub fn scripts_for_component(&self, path: &std::path::Path) -> &[PathBuf] {
        self.component_scripts.get(path).map_or(&[], Vec::as_slice)
    }

    pub fn component_script_gaps(&self) -> Vec<(&std::path::Path, &str)> {
        let mut gaps = self.component_resource_gaps();
        for (owner, scripts) in self.component_scripts() {
            for script in scripts {
                if let Some(reason) = self.parse_error(script) {
                    gaps.push((owner.as_path(), reason));
                }
            }
        }
        gaps.sort_unstable();
        gaps.dedup();
        gaps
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
        gaps.sort_unstable();
        gaps
    }
}

pub(super) fn resolve_scripts(
    diagnostics: &mut GraphFactDiagnostics,
    path: &std::path::Path,
    file_facts: &crate::codebase::ts_source::facts::TsFileFacts,
    root: &std::path::Path,
    inventory: &GraphFiles,
    resolver: &dyn ImportResolution,
) {
    // Inline scripts execute on import even when no external edge exists.
    if crate::codebase::ts_source::is_component(path) {
        diagnostics
            .component_scripts
            .entry(path.to_owned())
            .or_default();
    }
    for spec in &file_facts.component_scripts {
        // A web-root URL is a browser resource unless it names a visible source.
        let web_root = spec.strip_prefix('/');
        let target = match web_root {
            Some(relative) => Some(crate::codebase::ts_resolver::normalize_path(
                &no_mistakes_invocation::RepoPath::resolve_os_path(root, relative),
            )),
            None => resolver.resolve(spec, path),
        };
        if let Some(target) = target.filter(|p| {
            p.starts_with(root)
                && inventory.contains_visible(p)
                && crate::codebase::dependencies::extract::is_indexable(p)
        }) {
            diagnostics
                .component_scripts
                .entry(path.to_owned())
                .or_default()
                .push(target);
        } else if web_root.is_none() {
            diagnostics
                .component_resource_gaps
                .entry(path.to_owned())
                .or_insert_with(|| format!("cannot resolve external component script {spec}"));
        }
    }
}

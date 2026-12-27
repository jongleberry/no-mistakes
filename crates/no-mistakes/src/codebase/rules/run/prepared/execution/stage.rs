use super::{graph_rules, DepGraph, GraphStage, PreparedRuleFindings, PreparedRulesCheck, Result};
use crate::codebase::ts_source::SourceStore;

impl PreparedRulesCheck<'_> {
    pub(crate) fn run_stage(
        self,
        graph: Option<&DepGraph>,
        sources: &SourceStore,
        defer_suppression: bool,
        stage: GraphStage,
    ) -> Result<PreparedRuleFindings> {
        if stage != GraphStage::Postgres {
            return super::run(self, graph, Some(sources), defer_suppression, stage);
        }
        // The first stage already registered demands and checked the shared
        // plan. Resume only the remaining graph consumers on that same graph.
        let request = graph_rules::GraphRuleRequest {
            root: self.root,
            config: self.config,
            config_path: self.config_path,
            shared: self.shared,
            prepared_graph: self.prepared_graph,
            dependency_graph: graph,
            inferred_roots: self.inferred_roots,
            sources: Some(sources),
            tsconfig_catalog: Some(self.prepared_tsconfig_catalog),
            prepared_vitest_projects: self.prepared_vitest_projects,
            prepared_playwright_projects: self.prepared_playwright_projects,
        };
        let result = graph_rules::collect_stage(stage, request, Some(&self.session));
        let mut out = self
            .session
            .capture_check_result("graph-rules", result)?
            .unwrap_or_default();
        if !defer_suppression {
            super::suppress_findings(self.root, &mut out.findings, sources);
            super::suppress_findings(self.root, &mut out.advisories, sources);
        }
        Ok(PreparedRuleFindings {
            suppression_sources: vec![None; out.findings.len()],
            findings: out.findings,
            suppressed: out.suppressed,
            advisories: out.advisories,
        })
    }
}

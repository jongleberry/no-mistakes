use super::CheckFactPlan;

impl CheckFactPlan {
    // Low-effort rules may run without any embedded SQL or annotation profile.
    // Their providers still need value import and re-export facts.
    pub(in crate::codebase::check_facts) fn needs_executor_exports(&self) -> bool {
        self.sql_identifier_profiles.keys().any(|profile| {
            !profile.import_specifier.is_empty() && profile.has_selected_executor_names()
        })
    }

    pub(in crate::codebase::check_facts) fn requires_graph_symbols(&self) -> bool {
        self.graph.symbols || self.graph.never_reexports || self.graph.component_spreads
    }

    /// TS graph fact shapes guaranteed for every file collected with this
    /// plan. Several check-only flags populate the canonical `TsFileFacts`
    /// fields too; recording only `graph` would make a strict prepared graph
    /// reject facts that were already collected in the same parse pass.
    pub(in crate::codebase::check_facts) fn collected_ts_plan(
        &self,
    ) -> crate::codebase::ts_source::facts::TsFactPlan {
        let mut plan = self.graph;
        plan.imports |= self.needs_executor_exports()
            || self.query_annotation
            || self.query_annotation_heads
            || self.embedded_sql
            || !self.embedded_sql_options.is_empty();
        if self.imports {
            plan.include(crate::codebase::ts_source::facts::TsFactPlan::imports());
        }
        plan.module_bindings |= self.query_annotation_heads;
        plan.symbols = self.symbols || self.requires_graph_symbols();
        plan.member_reads |= self.member_reads;
        plan.source |= self.source
            || (self.raw_source
                && (self.react
                    || matches!(self.raw_source_paths, super::super::FamilyPathScope::All)));
        plan.react |= self.react;
        plan.queue_project |= self.queue;
        plan
    }
}

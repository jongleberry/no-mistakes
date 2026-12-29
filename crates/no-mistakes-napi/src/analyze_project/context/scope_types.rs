struct PreparedPlaywrightView {
    settings: no_mistakes::playwright::config::Settings,
    fact_plan: no_mistakes::codebase::check_facts::PlaywrightFactPlan,
}

struct PreparedScope {
    options: AnalyzeProjectOptions,
    ordinary_call_plan: Option<no_mistakes::codebase::queries::call_sites::prepared::OrdinaryCallSitesPlan>,
    ordinary_calls: Option<no_mistakes::codebase::queries::call_sites::prepared::OrdinaryCallSites>,
    traversal: SharedTraversalContext,
    facts: no_mistakes::codebase::check_facts::CheckFactMap,
    check_facts: no_mistakes::codebase::check_facts::CheckFactMap,
    symbol_facts: no_mistakes::codebase::check_facts::CheckFactMap,
    domain_facts: Option<no_mistakes::codebase::check_facts::CheckFactMap>,
    import_usages: HashMap<String, no_mistakes::codebase::import_usages::PreparedImportUsages>,
    server: Option<no_mistakes::server_routes::PreparedServerAnalysis>,
    check: Option<SharedCheckContext>,
    ci_topology:
        Option<std::sync::Arc<no_mistakes::codebase::ci_workflows::PreparedWorkflowTopologyInputs>>,
    /// The plan of the enabled rules, when they can read a graph of this scope.
    check_graph_plan: Option<GraphBuildPlan>,
    check_graph: Option<std::sync::Arc<no_mistakes::codebase::dependencies::graph::DepGraph>>,
    playwright: HashMap<String, PreparedPlaywrightView>,
    queue_reports: QueueReports,
    queue_traversal_keys: std::collections::HashSet<String>,
    server_indexed_reports: ReportCache<no_mistakes::server_routes::PreparedProjectReport>,
    server_traversal_keys: std::collections::HashSet<String>,
    server_reports: ReportCache<no_mistakes::server_routes::ProjectReport>,
    playwright_analyses: ReportCache<std::sync::Arc<no_mistakes::playwright::analysis::types::Analysis>>,
    react_analyses: ReportCache<
        no_mistakes::react_traits::Reported<no_mistakes::react_traits::ComponentFacts>,
    >,
}

// Reports can share fact collection while using different sets of graph files.
// Traversal can admit imports into skipped folders even with the same tsconfig.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
struct GraphProjection {
    covering_ownership: bool,
    dependency_scope: bool,
}

fn uses_dependency_scope(request: &AnalyzeReportRequest) -> bool {
    matches!(
        request.report_type.as_str(),
        "dependencies" | "dependents" | "related" | "flow" | "resolveCheckDependencies"
    )
}

fn uses_covering_ownership(request: &AnalyzeReportRequest) -> bool {
    uses_dependency_scope(request)
        || (request.report_type == "symbols"
            && request.options.get("mode").and_then(Value::as_str) == Some("signature-impact"))
}

type ReportCell<T> = std::sync::Arc<std::sync::OnceLock<Result<T, std::sync::Arc<str>>>>;
type ReportCache<T> = std::sync::Mutex<HashMap<String, ReportCell<T>>>;

struct ScopeFactPlan {
    files: Vec<PathBuf>,
    graph_files: Vec<PathBuf>,
    plan: no_mistakes::codebase::check_facts::CheckFactPlan,
    playwright: Option<no_mistakes::codebase::check_facts::PlaywrightFactPlan>,
    sources: std::sync::Arc<no_mistakes::codebase::ts_source::SourceStore>,
}

struct PreparedScopePlan {
    options: AnalyzeProjectOptions,
    demand_options: AnalyzeProjectOptions,
    ordinary_calls: Option<no_mistakes::codebase::queries::call_sites::prepared::OrdinaryCallSitesPlan>,
    root: PathBuf,
    traversal: SharedTraversalContext,
    primary: ScopeFactPlan,
    supplemental: ScopeFactPlan,
    supplemental_call_sites: ScopeFactPlan,
    domain: DomainFactPlan,
    configs: std::collections::HashSet<PathBuf>,
    import_usages: HashMap<String, no_mistakes::codebase::import_usages::PreparedImportUsages>,
    check: Option<SharedCheckContext>,
    ci_topology:
        Option<std::sync::Arc<no_mistakes::codebase::ci_workflows::PreparedWorkflowTopologyInputs>>,
    playwright: HashMap<String, PreparedPlaywrightView>,
    queue_traversal_keys: std::collections::HashSet<String>,
    server_traversal_keys: std::collections::HashSet<String>,
    session: std::sync::Arc<no_mistakes::codebase::analysis_session::AnalysisSession>,
}

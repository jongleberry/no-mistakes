pub(crate) mod analysis_hooks;
pub(crate) mod file_scope;
#[doc(hidden)]
pub mod globs;
mod graph;
mod graph_related;
mod lang;
mod outcomes;
mod resolver;
mod test_scope;
mod unread;
pub(crate) use test_scope::job_state_baseline_paths;
mod traversal;

pub use graph::{
    analyze_project, analyze_project_indexed, analyze_project_indexed_with_config,
    analyze_project_with_config, analyze_project_with_facts, analyze_project_with_prepared_facts,
    analyze_project_with_prepared_facts_and_catalog_and_session,
    analyze_project_with_prepared_facts_and_catalog_and_session_for_check,
    analyze_project_with_prepared_facts_indexed,
    analyze_project_with_prepared_facts_indexed_and_catalog_and_session, discover_source_files,
    RelatedDirection,
};
pub use graph_related::{related, PreparedProjectReport};
pub use no_mistakes_queue_engine::{
    boundary, extract, extract_model, extract_prefilter, graph_build, graph_model, job_options,
    source, types, worker_rate_limit, EmptyTestScope, PathRemapper, TestScopeMatcher,
};
pub use no_mistakes_queue_engine::{
    format_aggregate_warning, format_diagnostic, is_check_warning,
    is_worker_rate_limit_unresolved_diagnostic, relative_string, CheckFinding, CheckReport,
    CheckSeverity, Diagnostic, DiagnosticKind, Edge, EdgeKind, ProjectReport, QueueJobNode,
    QueueProducer, QueueWorker, Severity, WORKER_RATE_LIMIT_UNRESOLVED_MESSAGE,
};

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
pub(crate) mod tests;

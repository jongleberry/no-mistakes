pub(crate) mod asynq;
pub(crate) mod celery;
mod native;

use super::transaction_typescript;
use anyhow::Result;
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::dependencies::extract::ImportKind;
use no_mistakes_core::codebase::rules::analysis_policy::AnalysisDiagnostics;
use no_mistakes_core::codebase::rules::rule_set::GraphRule;
use no_mistakes_core::codebase::rules::{host::GraphRuleRequest, RuleFinding};
use no_mistakes_core::codebase::ts_resolver::ScopedImportResolver;
use no_mistakes_core::fx::PathSet;
use no_mistakes_rules_queues::queue_no_enqueue_in_transaction::host::ConfiguredModule;
use no_mistakes_rules_queues::queue_no_enqueue_in_transaction::RULE_ID;
use std::path::Path;
use std::sync::OnceLock;

pub(crate) const RULE: GraphRule = GraphRule {
    validate: transaction_typescript::validate_options,
    check,
};

fn check(
    request: &GraphRuleRequest<'_>,
    session: Option<&AnalysisSession>,
) -> Result<AnalysisDiagnostics> {
    let graph = request
        .dependency_graph
        .expect("graph rule requires canonical graph");
    // Only star calls need to resolve names supplied solely by configuration.
    let projection = OnceLock::new();
    let resolve = |from: &Path, spec: &str| {
        let Some((session, catalog)) = session.zip(request.tsconfig_catalog) else {
            return ConfiguredModule::Unknown;
        };
        let (resolver, workspace, visible) = projection.get_or_init(|| {
            let visible: PathSet = request
                .shared
                .graph_file_universe()
                .iter()
                .cloned()
                .collect();
            let resolver = ScopedImportResolver::new_in_session(catalog, &visible, session);
            (resolver, session.workspace(request.root), visible)
        });
        let result = resolver.classify_import(spec, from, workspace, visible, ImportKind::Static);
        if let Some(path) = result.visible_load_path(ImportKind::Static, visible) {
            ConfiguredModule::File(path.to_owned())
        } else if result.is_unresolved_external()
            && !spec.starts_with(['.', '/', '#'])
            && !resolver.matches_paths_alias(spec, from)
        {
            ConfiguredModule::External
        } else {
            ConfiguredModule::Unknown
        }
    };
    let mut result = transaction_typescript::check(
        request.root,
        request.config,
        graph,
        request.shared,
        &resolve,
    )?;
    asynq::collect(request, &mut result)?;
    celery::collect(request, &mut result)?;
    native::collect(request, &mut result)?;
    Ok(result)
}

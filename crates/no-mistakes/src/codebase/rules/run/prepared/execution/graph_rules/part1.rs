use super::{
    forbidden_dependencies, required_entrypoint_reachability, rule_enabled,
    unconstructed_error_class, GraphRuleRequest, Result, RuleFinding, FORBIDDEN_DEPENDENCIES,
    REQUIRED_ENTRYPOINT_REACHABILITY, UNCONSTRUCTED_ERROR_CLASS,
};
use crate::codebase::rules::nextjs_no_interrupt_below_loading as navigation;

pub(super) fn collect(
    request: &GraphRuleRequest<'_>,
    session: Option<&crate::codebase::analysis_session::AnalysisSession>,
    findings: &mut Vec<RuleFinding>,
    advisories: &mut Vec<RuleFinding>,
    suppressed: &mut Vec<no_mistakes_rule_kernel::suppression::SuppressedFinding>,
) -> Result<()> {
    let root = request.root;
    let config = request.config;
    let config_path = request.config_path;
    let shared = request.shared;
    let prepared_graph = request.prepared_graph;
    let dependency_graph = request.dependency_graph;
    let inferred_roots = request.inferred_roots;
    let sources = request.sources;
    if let Some(graph) = dependency_graph.filter(|_| rule_enabled(config, navigation::RULE_ID)) {
        let result =
            crate::perf_trace::rule("analysis.rules.nextjs-no-interrupt-below-loading", || {
                navigation::check(
                    root,
                    config,
                    shared,
                    graph,
                    sources,
                    inferred_roots,
                    session,
                )
            });
        let output = if let Some(session) = session {
            session.capture_check_result(navigation::RULE_ID, result)?
        } else {
            Some(result?)
        };
        if let Some(output) = output {
            findings.extend(output.findings);
            advisories.extend(output.advisories);
            suppressed.extend(output.suppressed);
        }
    }
    if rule_enabled(config, FORBIDDEN_DEPENDENCIES) {
        let consumer = "forbidden-dependencies";
        if dependency_graph.is_some()
            || session.is_none_or(|session| session.check_consumer_ready(consumer))
        {
            let result = (|| -> Result<()> {
                let diagnostics =
                    crate::perf_trace::rule("analysis.rules.forbidden-dependencies", || {
                        forbidden_dependencies::diagnostics_with_prepared_facts_and_graph(
                            root,
                            config,
                            forbidden_dependencies::PreparedConfig {
                                path: config_path,
                                sources,
                                session,
                            },
                            shared,
                            prepared_graph,
                            inferred_roots,
                            dependency_graph
                                .expect("forbidden-dependencies requires canonical graph"),
                        )
                    })?;
                findings.extend(diagnostics.findings);
                advisories.extend(diagnostics.advisories);

                Ok(())
            })();
            if let Some(session) = session {
                session.capture_check_result(consumer, result)?;
            } else {
                result?;
            }
        }
    }
    if rule_enabled(config, REQUIRED_ENTRYPOINT_REACHABILITY) {
        let consumer = "required-entrypoint-reachability";
        if dependency_graph.is_some()
            || session.is_none_or(|session| session.check_consumer_ready(consumer))
        {
            let result = (|| -> Result<()> {
                findings.extend(crate::perf_trace::rule(
                    "analysis.rules.required-entrypoint-reachability",
                    || {
                        required_entrypoint_reachability::check_with_graph_and_inferred(
                            root,
                            config,
                            shared.graph_file_universe(),
                            dependency_graph.expect(
                                "required-entrypoint-reachability requires canonical graph",
                            ),
                            inferred_roots,
                            sources,
                        )
                    },
                )?);

                Ok(())
            })();
            if let Some(session) = session {
                if let Err(error) = result {
                    session.capture_application_error(
                        root,
                        config,
                        consumer,
                        shared.graph_file_universe(),
                        error,
                    )?;
                }
            } else {
                result?;
            }
        }
    }
    if rule_enabled(config, UNCONSTRUCTED_ERROR_CLASS) {
        let consumer = "unconstructed-error-class";
        if dependency_graph.is_some()
            || session.is_none_or(|session| session.check_consumer_ready(consumer))
        {
            let result = (|| -> Result<()> {
                let diagnostics =
                    crate::perf_trace::rule("analysis.rules.unconstructed-error-class", || {
                        unconstructed_error_class::check_with_graph(
                            root,
                            config,
                            dependency_graph
                                .expect("unconstructed-error-class requires canonical graph"),
                        )
                    })?;
                findings.extend(diagnostics.findings);
                advisories.extend(diagnostics.advisories);

                Ok(())
            })();
            if let Some(session) = session {
                session.capture_check_result(consumer, result)?;
            } else {
                result?;
            }
        }
    }
    Ok(())
}

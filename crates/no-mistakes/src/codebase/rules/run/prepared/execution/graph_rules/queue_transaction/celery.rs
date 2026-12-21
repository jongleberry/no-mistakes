mod bindings;
mod blocks;
mod calls;
mod scope;
#[cfg(test)]
mod tests;
mod walk;

use super::{GraphRuleRequest, Result, RuleFinding, RULE_ID};
use crate::codebase::rules::analysis_policy::AnalysisDiagnostics;
use crate::codebase::rules::selected_rule_files_matching_with_sources;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_rules_queues::queue_no_enqueue_in_transaction::options::{Options, Targets};
use ruff_python_ast::ModModule;
use std::path::Path;
use std::sync::Arc;

pub(super) fn collect(
    request: &GraphRuleRequest<'_>,
    output: &mut AnalysisDiagnostics,
) -> Result<()> {
    let Some(sources) = request.sources else {
        return Ok(());
    };
    for rule in request.config.rule_applications(RULE_ID) {
        let options = rule.try_rule_options::<Options>()?;
        let targets = options.targets()?;
        if !has_celery_publisher(&targets) || targets.begins.is_empty() {
            continue;
        }
        let files = selected_rule_files_matching_with_sources(
            request.root,
            request.config,
            rule,
            &sources.inventory().paths(),
            sources,
            |p| p.extension().is_some_and(|e| e == "py"),
        )?;
        let policy = request.config.effective_rule_analysis(rule)?.unanalyzable;
        for path in files {
            let Some((source, module)) = input(sources, request.root, &path, policy, output) else {
                continue;
            };
            for (line, method, kind) in walk::violations(&module, &source, &targets) {
                let file = relative_slash_path(request.root, &path);
                match kind {
                    calls::FindingKind::Definite(task) => {
                        let label = task.as_deref().map_or_else(
                            || "Celery task".to_owned(),
                            |name| format!("Celery task `{name}`"),
                        );
                        let body = format!(
                            "{label} may run before the transaction commits. Enqueue after commit or use a transactional outbox."
                        );
                        output.findings.push(RuleFinding {
                            rule: RULE_ID.into(),
                            file,
                            line,
                            message: format_message(rule.message.as_deref(), body),
                            import: Some(method.into()),
                            target: task,
                            causes: Vec::new(),
                            uncovered_lines: Vec::new(),
                        });
                    }
                    calls::FindingKind::UnanalyzableExternal => {
                        let body = format!(
                            "Cannot verify Celery `.{method}(...)` inside transaction because its receiver comes from outside this module. Bind the task or Celery app locally, or move the call after commit."
                        );
                        output.unanalyzable(
                            policy,
                            RuleFinding {
                                rule: RULE_ID.into(),
                                file,
                                line,
                                message: format_message(rule.message.as_deref(), body),
                                import: Some(method.into()),
                                target: Some("unanalyzable".into()),
                                causes: Vec::new(),
                                uncovered_lines: Vec::new(),
                            },
                        );
                    }
                    calls::FindingKind::UnanalyzableRebound => {
                        let body = format!(
                            "Cannot verify Celery `.{method}(...)` inside transaction because its receiver is conditionally rebound across branches. Keep the task or Celery app binding unambiguous, or move the call after commit."
                        );
                        output.unanalyzable(
                            policy,
                            RuleFinding {
                                rule: RULE_ID.into(),
                                file,
                                line,
                                message: format_message(rule.message.as_deref(), body),
                                import: Some(method.into()),
                                target: Some("unanalyzable".into()),
                                causes: Vec::new(),
                                uncovered_lines: Vec::new(),
                            },
                        );
                    }
                }
            }
        }
    }
    Ok(())
}

fn format_message(prefix: Option<&str>, body: String) -> String {
    match prefix {
        Some(p) => format!("{p}: {body}"),
        None => body,
    }
}

fn has_celery_publisher(targets: &Targets<'_>) -> bool {
    ["delay", "apply_async", "send_task"]
        .iter()
        .any(|method| targets.publishers.contains(&("celery", method)))
}

fn input(
    sources: &SourceStore,
    root: &Path,
    path: &Path,
    policy: crate::config::v2::Unanalyzable,
    output: &mut AnalysisDiagnostics,
) -> Option<(Arc<str>, Arc<ModModule>)> {
    let reason = match sources.read_source_path(path) {
        Ok(source) => {
            if let Some(module) = sources.python_module(path, &source) {
                return Some((source, module));
            }
            "failed to parse Python source".to_owned()
        }
        Err(error) => format!("failed to read Python source ({error})"),
    };
    let message = format!(
        "Cannot check Celery enqueues because analysis {reason}. Fix the file and rerun the check."
    );
    output.unanalyzable(
        policy,
        RuleFinding {
            rule: RULE_ID.into(),
            file: relative_slash_path(root, path),
            line: 1,
            message,
            import: None,
            target: Some("unanalyzable".into()),
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
        },
    );
    None
}

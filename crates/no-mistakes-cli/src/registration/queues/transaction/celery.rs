mod bindings;
mod blocks;
mod calls;
mod consumers;
mod functions;
mod generators;
mod helpers;
mod publish;
mod reads;
mod roots;
mod scope;
mod walk;

use super::{GraphRuleRequest, Result, RuleFinding, RULE_ID};
use no_mistakes_core::codebase::rules::analysis_policy::AnalysisDiagnostics;
use no_mistakes_core::codebase::rules::host::selected_rule_files_matching_with_sources;
use no_mistakes_core::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use no_mistakes_rules_queues::queue_no_enqueue_in_transaction::options::{Options, Targets};
use ruff_python_ast::ModModule;
use std::path::Path;
use std::sync::Arc;

pub(crate) fn collect(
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
        let roots = roots::import_roots(
            request.root,
            &request.config.tests.python.packages,
            &sources.inventory().paths(),
        );
        for path in files {
            let Some((source, module)) = input(
                sources,
                request.root,
                &path,
                policy,
                rule.message.as_deref(),
                output,
            ) else {
                continue;
            };
            let file = relative_slash_path(request.root, &path);
            let module_file = roots
                .iter()
                .find(|dir| path.starts_with(dir))
                .map_or_else(|| file.clone(), |dir| relative_slash_path(dir, &path));
            for (line, method, kind) in walk::violations(&module, &source, &targets, &module_file) {
                let file = file.clone();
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
                            message: with_message(rule.message.as_deref(), body),
                            import: Some(method.into()),
                            target: task,
                            causes: Vec::new(),
                            uncovered_lines: Vec::new(),
                        });
                    }
                    calls::FindingKind::UnanalyzableExternal
                    | calls::FindingKind::UnanalyzableRebound
                    | calls::FindingKind::UnanalyzableInitialization
                    | calls::FindingKind::UnanalyzableGlobal
                    | calls::FindingKind::UnanalyzableConsumption
                    | calls::FindingKind::UnanalyzableBind
                    | calls::FindingKind::UnanalyzableRecursive
                    | calls::FindingKind::UnanalyzableCallable
                    | calls::FindingKind::UnanalyzableLimit
                    | calls::FindingKind::UnanalyzableArgument
                    | calls::FindingKind::UnanalyzableHelper
                    | calls::FindingKind::UnanalyzableReboundTx => {
                        let body = match kind {
                            calls::FindingKind::UnanalyzableExternal => format!(
                                "Cannot verify Celery `.{method}(...)` inside transaction because its receiver comes from outside this module. Bind the task or Celery app locally, or move the call after commit."
                            ),
                            calls::FindingKind::UnanalyzableRebound => format!(
                                "Cannot verify Celery `.{method}(...)` inside transaction because its receiver is conditionally rebound across branches. Keep the task or Celery app binding unambiguous, or move the call after commit."
                            ),
                            calls::FindingKind::UnanalyzableInitialization => "Cannot verify Celery enqueues through this helper because module bindings change after the call. Call the helper after module initialization or move the enqueue after commit.".to_owned(),
                            calls::FindingKind::UnanalyzableBind => format!("Cannot verify Celery `.{method}(...)` inside transaction because the task decorator or its `bind` option is unresolved. Use a known Celery decorator with a literal boolean or move the call after commit."),
                            calls::FindingKind::UnanalyzableRecursive => "Cannot verify Celery enqueues through a recursive nested helper. Check its recursive calls or move the enqueue after commit.".to_owned(),
                            calls::FindingKind::UnanalyzableConsumption => "Cannot verify whether this generator publishes a Celery task before commit. Consume it after the transaction or make iteration explicit.".to_owned(),
                            calls::FindingKind::UnanalyzableGlobal => format!("Cannot verify Celery `.{method}(...)` inside transaction because a function can rebind the global receiver. Keep the binding stable or move the call after commit."),
                            calls::FindingKind::UnanalyzableCallable => "Cannot verify Celery enqueues because an earlier call can replace the helper. Keep the callable binding unambiguous or move the call after commit.".to_owned(),
                            calls::FindingKind::UnanalyzableLimit => "Cannot finish checking Celery enqueues because nested helper expansion reached its limit. Simplify the helper call chain or check the remaining calls manually.".to_owned(),
                            calls::FindingKind::UnanalyzableArgument => format!(
                                "Cannot verify Celery `.{method}(...)` inside transaction because its receiver is a helper parameter. Bind the task locally or move the call after commit."
                            ),
                            calls::FindingKind::UnanalyzableHelper => format!(
                                "Cannot verify Celery `.{method}(...)` inside transaction because the helper is conditionally rebound across branches. Keep the helper binding unambiguous, or move the call after commit."
                            ),
                            calls::FindingKind::UnanalyzableReboundTx => format!(
                                "Cannot verify Celery `.{method}(...)` because its enclosing transaction boundary is conditionally rebound across branches. Keep the transaction boundary unambiguous, or move the call after commit."
                            ),
                            calls::FindingKind::Definite(_) => unreachable!(),
                        };
                        output.unanalyzable(
                            policy,
                            RuleFinding {
                                rule: RULE_ID.into(),
                                file,
                                line,
                                message: with_message(rule.message.as_deref(), body),
                                import: (!method.is_empty()).then(|| method.into()),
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

fn has_celery_publisher(targets: &Targets<'_>) -> bool {
    ["delay", "apply_async", "send_task", "retry"]
        .iter()
        .any(|method| targets.publishers.contains(&("celery", method)))
}

pub(crate) fn input(
    sources: &SourceStore,
    root: &Path,
    path: &Path,
    policy: no_mistakes_core::config::v2::Unanalyzable,
    rule_message: Option<&str>,
    output: &mut AnalysisDiagnostics,
) -> Option<(Arc<str>, Arc<ModModule>)> {
    let reason = match sources.read_source_path(path) {
        Ok(source) => {
            if let Ok(module) = sources.python_module(path, &source) {
                return Some((source, module));
            }
            "failed to parse Python source".to_owned()
        }
        Err(error) => format!("failed to read Python source ({error})"),
    };
    let message = with_message(
        rule_message,
        format!("Cannot check Celery enqueues because analysis {reason}. Fix the file and rerun the check."),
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

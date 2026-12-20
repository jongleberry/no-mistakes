#[cfg(test)]
mod tests;
use super::{GraphRuleRequest, Result, RuleFinding, RULE_ID};
use crate::codebase::{rules::analysis_policy::AnalysisDiagnostics, ts_source::SourceStore};
use crate::codebase::{
    rules::selected_rule_files_matching_with_sources, ts_source::relative_slash_path,
};
use no_mistakes_dynamodb_engine::go::syntax::{
    arg, binding, calls, executable, functions, imports, literal, scope_end, selector, stable, text,
};
use no_mistakes_rules_queues::queue_no_enqueue_in_transaction::options::{Options, Targets};
use std::{path::Path, sync::Arc};
use tree_sitter::Node;

const ASYNQ: &str = "github.com/hibiken/asynq";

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
        if !targets.publishers.contains(&(ASYNQ, "Enqueue")) || targets.transactions.is_empty() {
            continue;
        }
        let files = selected_rule_files_matching_with_sources(
            request.root,
            request.config,
            rule,
            &sources.inventory().paths(),
            sources,
            |p| p.extension().is_some_and(|e| e == "go"),
        )?;
        let policy = request.config.effective_rule_analysis(rule)?.unanalyzable;
        for path in files {
            let Some((source, tree)) = input(sources, request.root, &path, policy, output) else {
                continue;
            };
            let root = tree.root_node();
            let packages = imports(root, &source);
            let Some(&(sdk, _)) = packages.iter().find(|(_, path)| *path == ASYNQ) else {
                continue;
            };
            for function in functions(root) {
                for (line, method, task) in violations(function, &source, sdk, &packages, &targets)
                {
                    let label = task.map_or_else(
                        || "Asynq task".to_owned(),
                        |name| format!("Asynq task `{name}`"),
                    );
                    let body = format!(
                        "{label} may run before the transaction commits. Enqueue after commit or use a transactional outbox."
                    );
                    output.findings.push(RuleFinding {
                        rule: RULE_ID.into(),
                        file: relative_slash_path(request.root, &path),
                        line,
                        message: rule
                            .message
                            .as_ref()
                            .map_or_else(|| body.clone(), |prefix| format!("{prefix}: {body}")),
                        import: Some(method.into()),
                        target: task.map(str::to_owned),
                        causes: Vec::new(),
                        uncovered_lines: Vec::new(),
                    });
                }
            }
        }
    }
    Ok(())
}

fn violations<'s>(
    function: Node<'_>,
    source: &'s str,
    sdk: &str,
    packages: &[(&str, &str)],
    targets: &Targets<'_>,
) -> Vec<(usize, &'s str, Option<&'s str>)> {
    let mut result = Vec::new();
    if !stable(function, source, sdk, None) {
        return result;
    }
    let mut clients = Vec::new();
    let mut tasks = Vec::new();
    // Calls arrive before their arguments, so mark direct submissions when we
    // encounter the transaction and resolve them after visiting local bindings.
    let mut submissions = std::collections::HashSet::new();
    for invocation in calls(function) {
        let Some((receiver, method)) = selector(invocation, source) else {
            continue;
        };
        if (receiver, method) == (sdk, "NewClient") {
            if let Some(id) = binding(invocation)
                .filter(|id| stable(function, source, text(*id, source), Some(*id)))
            {
                clients.push((text(id, source), scope_end(id)));
            }
            continue;
        }
        if (receiver, method) == (sdk, "NewTask") {
            if let Some(id) = binding(invocation)
                .filter(|id| stable(function, source, text(*id, source), Some(*id)))
            {
                if let Some(name) = arg(invocation, 0).and_then(|n| literal(n, source)) {
                    tasks.push((text(id, source), name, scope_end(id)));
                }
            }
            continue;
        }
        if submissions.remove(&invocation.id()) {
            let send = invocation;
            let client = receiver;
            if !clients
                .iter()
                .any(|&(id, end)| id == client && send.end_byte() <= end)
            {
                continue;
            }
            let Some(task) = arg(send, usize::from(method == "EnqueueContext")) else {
                continue;
            };
            let name = if selector(task, source) == Some((sdk, "NewTask")) {
                arg(task, 0).and_then(|n| literal(n, source))
            } else {
                tasks
                    .iter()
                    .find(|(id, _, end)| *id == text(task, source) && send.end_byte() <= *end)
                    .map(|t| t.1)
            };
            result.push((send.start_position().row + 1, method, name));
            continue;
        }
        let Some(&(_, module)) = packages.iter().find(|(name, _)| *name == receiver) else {
            continue;
        };
        let Some(&index) = targets.transactions.get(&(module, method)) else {
            continue;
        };
        if !stable(function, source, receiver, None) {
            continue;
        }
        let Some(callback) = arg(invocation, index).filter(|n| n.kind() == "func_literal") else {
            continue;
        };
        for send in executable(callback, true) {
            if send.kind() == "call_expression"
                && selector(send, source)
                    .is_some_and(|(_, method)| matches!(method, "Enqueue" | "EnqueueContext"))
            {
                submissions.insert(send.id());
            }
        }
    }
    result
}

fn input(
    sources: &SourceStore,
    root: &Path,
    path: &Path,
    policy: crate::config::v2::Unanalyzable,
    output: &mut AnalysisDiagnostics,
) -> Option<(Arc<str>, tree_sitter::Tree)> {
    let reason = match sources.read_source_path(path) {
        Ok(source) => {
            if let Some(tree) = sources
                .go_tree(path, &source)
                .filter(|tree| !tree.root_node().has_error())
            {
                return Some((source, tree));
            }
            "failed to parse Go source".to_owned()
        }
        Err(error) => format!("failed to read Go source ({error})"),
    };
    let message = format!(
        "Cannot check Asynq enqueues because analysis {reason}. Fix the file and rerun the check."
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

use super::{GraphRuleRequest, Result, RuleFinding, RULE_ID};
use crate::codebase::{
    rules::selected_rule_files_matching_with_sources, ts_source::relative_slash_path,
};
use no_mistakes_dynamodb_engine::go::syntax::{
    arg, binding, call, children, imports, literal, selector, stable, statements, text,
};
use no_mistakes_rules_queues::queue_no_enqueue_in_transaction::options::{Options, Targets};
use tree_sitter::Node;

const ASYNQ: &str = "github.com/hibiken/asynq";

pub(super) fn collect(
    request: &GraphRuleRequest<'_>,
    findings: &mut Vec<RuleFinding>,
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
        for path in files {
            let source = sources.read_source_path(&path)?;
            let Some(tree) = sources.go_tree(&path, &source) else {
                continue;
            };
            let root = tree.root_node();
            if root.has_error() {
                continue;
            }
            let packages = imports(root, &source);
            let Some(&(sdk, _)) = packages.iter().find(|(_, path)| *path == ASYNQ) else {
                continue;
            };
            for function in children(root).filter(|n| n.kind() == "function_declaration") {
                for (line, task) in violations(function, &source, sdk, &packages, &targets) {
                    let body=format!("Asynq task `{task}` may run before the transaction commits. Enqueue after commit or use a transactional outbox.");
                    findings.push(RuleFinding {
                        rule: RULE_ID.into(),
                        file: relative_slash_path(request.root, &path),
                        line,
                        message: rule
                            .message
                            .as_ref()
                            .map_or_else(|| body.clone(), |prefix| format!("{prefix}: {body}")),
                        import: Some("Enqueue".into()),
                        target: Some(task.into()),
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
) -> Vec<(usize, &'s str)> {
    let mut result = Vec::new();
    if !stable(function, source, sdk, None) {
        return result;
    }
    let mut clients = Vec::new();
    let mut tasks = Vec::new();
    for stmt in statements(function) {
        let Some(invocation) = call(stmt) else {
            continue;
        };
        let Some((receiver, method)) = selector(invocation, source) else {
            continue;
        };
        if (receiver, method) == (sdk, "NewClient") {
            if let Some(id) =
                binding(stmt).filter(|id| stable(function, source, text(*id, source), Some(*id)))
            {
                clients.push(text(id, source));
            }
            continue;
        }
        if (receiver, method) == (sdk, "NewTask") {
            if let Some(id) =
                binding(stmt).filter(|id| stable(function, source, text(*id, source), Some(*id)))
            {
                if let Some(name) = arg(invocation, 0).and_then(|n| literal(n, source)) {
                    tasks.push((text(id, source), name));
                }
            }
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
        for send in statements(callback).filter_map(call) {
            let Some((client, "Enqueue")) = selector(send, source) else {
                continue;
            };
            if !clients.contains(&client) {
                continue;
            }
            let Some(task) = arg(send, 0) else { continue };
            let name = if selector(task, source) == Some((sdk, "NewTask")) {
                arg(task, 0).and_then(|n| literal(n, source))
            } else {
                tasks
                    .iter()
                    .find(|(id, _)| *id == text(task, source))
                    .map(|t| t.1)
            };
            if let Some(name) = name {
                result.push((send.start_position().row + 1, name));
            }
        }
    }
    result
}

mod jobs;
mod kafka;
use super::{GraphRuleRequest, Result, RuleFinding, RULE_ID};
use crate::codebase::{
    rules::{analysis_policy::AnalysisDiagnostics, selected_rule_files_matching_with_sources},
    ts_source::relative_slash_path,
};
use no_mistakes_dynamodb_engine::go::syntax::{children, text};
use no_mistakes_rules_queues::queue_no_enqueue_in_transaction::options::{Options, Targets};
use tree_sitter::Node;

const GO: (&str, &str) = ("github.com/segmentio/kafka-go", "WriteMessages");
const RUST: (&str, &str) = ("rdkafka", "send_result");
type Hit = (usize, String, String);

fn enabled(ext: &str, t: &Targets<'_>) -> bool {
    match ext {
        "go" => t.publishers.contains(&GO),
        "rs" => t.publishers.contains(&RUST),
        "rb" => t
            .publishers
            .iter()
            .any(|(_, m)| matches!(*m, "perform_async" | "perform_later")),
        "php" => t.publishers.iter().any(|(_, m)| *m == "dispatch"),
        _ => false,
    }
}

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
        if targets.transactions.is_empty() {
            continue;
        }
        let files = selected_rule_files_matching_with_sources(
            request.root,
            request.config,
            rule,
            &sources.inventory().paths(),
            sources,
            |p| {
                p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|ext| enabled(ext, &targets))
            },
        )?;
        let policy = request.config.effective_rule_analysis(rule)?.unanalyzable;
        for path in files {
            let finding = |line, message, import, target| RuleFinding {
                rule: RULE_ID.into(),
                file: relative_slash_path(request.root, &path),
                line,
                message,
                import,
                target: Some(target),
                causes: Vec::new(),
                uncovered_lines: Vec::new(),
            };
            let input = sources
                .read_source_path(&path)
                .map_err(|e| format!("read source ({e})"))
                .and_then(|source| {
                    sources
                        .queue_tree(&path, &source)
                        .filter(|tree| !tree.root_node().has_error())
                        .map(|tree| (source, tree))
                        .ok_or_else(|| "parse source".to_owned())
                });
            let (source, tree) = match input {
                Ok(pair) => pair,
                Err(reason) => {
                    let message=format!("Cannot check queue submissions because analysis failed to {reason}. Fix the file and rerun the check.");
                    output.unanalyzable(policy, finding(1, message, None, "unanalyzable".into()));
                    continue;
                }
            };
            let root = tree.root_node();
            let hits = match path.extension().and_then(|x| x.to_str()) {
                Some("go") => kafka::go(root, &source, &targets),
                Some("rs") => kafka::rust(root, &source, &targets),
                _ => jobs::check(root, &source, &targets),
            };
            for (line, method, target) in hits {
                let body=format!("Submission to `{target}` may run before the transaction commits. Publish after commit or use a transactional outbox.");
                let message = rule
                    .message
                    .as_ref()
                    .map_or_else(|| body.clone(), |prefix| format!("{prefix}: {body}"));
                output
                    .findings
                    .push(finding(line, message, Some(method), target));
            }
        }
    }
    Ok(())
}

fn walk<'a>(root: Node<'a>, skip: &[&str]) -> Vec<Node<'a>> {
    let mut stack = vec![root];
    let mut nodes = Vec::new();
    while let Some(node) = stack.pop() {
        if !skip.contains(&node.kind()) {
            stack.extend(children(node));
            nodes.push(node);
        }
    }
    nodes
}

fn arg(call: Node<'_>, index: usize) -> Option<Node<'_>> {
    children(call.child_by_field_name("arguments")?)
        .filter(|n| !n.is_extra())
        .nth(index)
}

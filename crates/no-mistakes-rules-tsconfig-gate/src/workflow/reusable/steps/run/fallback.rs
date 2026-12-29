use super::{
    unresolved_step_stops_job, RunStepConfiguration, RunStepState, StaticBool, StaticValue,
    Uncertainty, Value,
};
use crate::command_scan;
use tree_sitter::Parser;

pub(super) fn stops_job(
    step: &Value,
    run: &str,
    uncertainty: Option<Uncertainty>,
    configuration: &RunStepConfiguration<'_, '_>,
    state: &mut RunStepState<'_>,
) -> bool {
    if uncertainty.is_some() || !succeeds(run) {
        return unresolved_step_stops_job(configuration, state);
    }
    // Both paths succeed, but the command itself may fail. Record the step
    // outcome without crediting a masked typecheck or assuming a clean checkout.
    if configuration.condition == StaticBool::True {
        state
            .step_outcomes
            .record(step, StaticValue::String("success".to_string()));
    }
    false
}

fn succeeds(run: &str) -> bool {
    run.contains("||")
        && guarded_command(run).is_some_and(|command| {
            command_scan::shell_body_has_safe_static_shape(command)
                && command_scan::static_tokens(command)
                    .is_some_and(|tokens| !matches!(tokens[0].as_str(), "exit" | "return"))
        })
}

// Require a complete foreground OR-list. A later command in this shell
// could be skipped on failure, or change the final status on success.
fn guarded_command(run: &str) -> Option<&str> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_bash::LANGUAGE.into())
        .ok()?;
    let tree = parser.parse(run, None)?;
    let root = tree.root_node();
    let mut cursor = root.walk();
    let mut statements = root
        .children(&mut cursor)
        .filter(|node| !matches!(node.kind(), "comment" | ";"));
    let list = statements.next()?;
    if root.has_error() || statements.next().is_some() || list.kind() != "list" {
        return None;
    }
    let left = list.child(0)?;
    let right = list.child(2)?;
    (left.kind() == "command"
        && list.child(1)?.kind() == "||"
        && right.kind() == "command"
        && command_scan::static_tokens(&run[right.byte_range()])? == ["exit", "0"])
    .then(|| &run[left.byte_range()])
}

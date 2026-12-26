//! YAML source lines for findings inside one run script.

use crate::script_expressions::StepRun;
use crate::shell_commands::RunStep;

pub(super) fn script_line(script: &str, offset: usize) -> usize {
    script.as_bytes()[..offset.min(script.len())]
        .iter()
        .filter(|byte| **byte == b'\n')
        .count()
        + 1
}

pub(super) fn source_line(
    located: &[StepRun],
    step: &RunStep,
    script: &str,
    script_line: usize,
    token: &str,
) -> usize {
    if let Some(line) = step.alias_line {
        return line;
    }
    let Some(located) = located
        .iter()
        .find(|item| item.job == step.job && item.step == step.step + 1 && !item.lines.is_empty())
    else {
        return step.line + script_line - 1;
    };
    if script.lines().count() == located.lines.len() {
        let index = script_line.saturating_sub(1);
        return located.lines.get(index).map(|(line, _)| *line).unwrap_or(1);
    }
    located
        .lines
        .iter()
        .find(|(_, text)| text.contains(token))
        .map(|(line, _)| *line)
        .unwrap_or(located.lines[0].0)
}

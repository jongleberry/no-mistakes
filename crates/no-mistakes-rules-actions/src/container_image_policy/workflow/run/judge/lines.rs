//! YAML source lines for findings inside one run script.

use crate::script_expressions::StepRun;
use crate::shell_commands::RunStep;

pub(super) struct LineIndex<'a> {
    newline_offsets: Vec<usize>,
    total_lines: usize,
    step_line: usize,
    alias_line: Option<usize>,
    located: Option<&'a [(usize, String)]>,
}

impl<'a> LineIndex<'a> {
    pub(super) fn new(located: &'a [StepRun], step: &RunStep, script: &str) -> Self {
        let newline_offsets = script
            .bytes()
            .enumerate()
            .filter_map(|(index, byte)| (byte == b'\n').then_some(index))
            .collect();
        let located = located
            .iter()
            .find(|item| {
                item.job == step.job && item.step == step.step + 1 && !item.lines.is_empty()
            })
            .map(|item| item.lines.as_slice());
        Self {
            newline_offsets,
            total_lines: script.lines().count(),
            step_line: step.line,
            alias_line: step.alias_line,
            located,
        }
    }

    pub(super) fn script_line(&self, offset: usize) -> usize {
        self.newline_offsets
            .partition_point(|index| *index < offset)
            + 1
    }

    pub(super) fn source_line(&self, script_line: usize, token: &str) -> usize {
        if let Some(line) = self.alias_line {
            return line;
        }
        let Some(located) = self.located else {
            return self.step_line + script_line - 1;
        };
        if self.total_lines == located.len() {
            let index = script_line.saturating_sub(1);
            return located.get(index).map(|(line, _)| *line).unwrap_or(1);
        }
        located
            .iter()
            .find(|(_, text)| text.contains(token))
            .map(|(line, _)| *line)
            .unwrap_or(located[0].0)
    }
}

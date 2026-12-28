//! YAML source lines for findings inside one run script.

use crate::script_expressions::StepRun;
use crate::shell_commands::RunStep;
use rustc_hash::FxHashMap;

pub(in crate::container_image_policy::workflow::run) struct LocatedLines<'a> {
    by_step: FxHashMap<(&'a str, usize), &'a [(usize, String)]>,
}

impl<'a> LocatedLines<'a> {
    pub(in crate::container_image_policy::workflow::run) fn new(located: &'a [StepRun]) -> Self {
        let by_step = located
            .iter()
            .filter(|item| !item.lines.is_empty())
            .map(|item| ((item.job.as_str(), item.step), item.lines.as_slice()))
            .collect();
        Self { by_step }
    }

    pub(in crate::container_image_policy::workflow::run) fn for_step(
        &self,
        step: &RunStep,
    ) -> Option<&'a [(usize, String)]> {
        self.by_step
            .get(&(step.job.as_str(), step.step + 1))
            .copied()
    }
}

pub(super) struct LineIndex<'a> {
    newline_offsets: Vec<usize>,
    total_lines: usize,
    step_line: usize,
    alias_line: Option<usize>,
    located: Option<&'a [(usize, String)]>,
}

impl<'a> LineIndex<'a> {
    pub(super) fn new(
        located: Option<&'a [(usize, String)]>,
        step: &RunStep,
        script: &str,
    ) -> Self {
        let newline_offsets = script
            .bytes()
            .enumerate()
            .filter_map(|(index, byte)| (byte == b'\n').then_some(index))
            .collect();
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

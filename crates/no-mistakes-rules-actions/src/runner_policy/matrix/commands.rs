use super::{
    expand_matrix_for_paths, parse_matrix_path, scalar_string, LookupBudget, MAX_LOOKUP_WORK,
};
use crate::run_scripts::{run_scripts, RunScript};
use crate::script_expressions::interpolated_expression_end;
use crate::script_expressions::StepRun;
use serde_yaml::{Mapping, Value};
use std::collections::BTreeSet;

#[derive(Default)]
pub(crate) struct Variant {
    pub(crate) multiple: bool,
    labels: Vec<(std::ops::RangeInclusive<usize>, String)>,
    // Each inserted newline continues the same source line as its interpolation.
    inserted: Vec<usize>,
    // Rendered end line and byte offset of each consumed source newline.
    // Text after a command separator belongs to the closing source line.
    consumed: Vec<(usize, usize)>,
}

impl Variant {
    pub(crate) fn label(&self, line: usize) -> &str {
        self.labels
            .iter()
            .find(|(range, _)| range.contains(&line))
            .map_or("", |(_, label)| label.as_str())
    }

    pub(crate) fn expanded(&self) -> bool {
        !self.labels.is_empty()
    }

    pub(crate) fn remap(&self, step: Option<&StepRun>, script: &str) -> Option<StepRun> {
        let step = step.filter(|_| !self.inserted.is_empty() || !self.consumed.is_empty())?;
        let lines = script
            .lines()
            .enumerate()
            .map(|(index, _)| {
                let original = index - self.inserted.partition_point(|line| *line <= index);
                let original = original + self.consumed.partition_point(|(line, _)| *line < index);
                step.lines
                    .get(original)
                    .map(|(line, _)| (*line, String::new()))
            })
            .collect::<Option<_>>()?;
        Some(StepRun {
            job: step.job.clone(),
            step: step.step,
            item_line: step.item_line,
            lines,
        })
    }
}

/// Only command policies consume expanded scripts. Other readers need the original
/// expression text, and every reader uses the original job key for source locations.
pub(crate) fn command_scripts(
    action: bool,
    value: &Value,
) -> impl Iterator<Item = (RunScript, Variant)> + '_ {
    run_scripts(action, value)
        .into_iter()
        .flat_map(move |body| {
            let mut variants = Vec::new();
            let job = value
                .get("jobs")
                .and_then(|jobs| jobs.get(&body.job))
                .and_then(Value::as_mapping);
            let complete = !body.composite
                && job.is_some_and(|job| {
                    expand(job, &body.script, |script, variant| {
                        let mut rendered = body.clone();
                        rendered.script = script;
                        variants.push((rendered, variant));
                    })
                });
            if !complete {
                // Let each policy apply its existing unanalyzable setting to unresolved commands.
                variants.push((body, Variant::default()));
            }
            if variants.len() > 1 {
                for (_, variant) in &mut variants {
                    variant.multiple = true;
                }
            }
            variants
        })
}

mod segments;
pub(crate) use segments::has_matrix_command;
use segments::{segments, Segment};

pub(crate) fn expand(job: &Mapping, source: &str, mut emit: impl FnMut(String, Variant)) -> bool {
    let Some(parts) = segments(source) else {
        return false;
    };
    let paths: Vec<_> = parts
        .iter()
        .filter_map(|part| match part {
            Segment::MatrixPath(_, path) | Segment::Argument(_, path) => Some(path.as_slice()),
            Segment::Literal(_) | Segment::Break => None,
        })
        .collect();
    if paths.is_empty() {
        return false;
    }
    let Ok(expanded) = expand_matrix_for_paths(job, &paths) else {
        return false;
    };
    let mut complete = expanded.reason.is_none();
    let mut seen = BTreeSet::new();
    let mut budget = LookupBudget::with_limit(MAX_LOOKUP_WORK);
    for row in expanded.rows {
        let mut script = String::new();
        let mut labels = Vec::new();
        let mut inserted = Vec::new();
        let mut consumed = Vec::new();
        let mut breaks = Vec::new();
        let mut line = 0;
        for part in &parts {
            match part {
                Segment::Break => breaks.push((script.len(), line, labels.len())),
                // Actions renders absent properties as empty. Defined arguments
                // stay dynamic, even when the executable comes from the matrix.
                Segment::Argument(original, path)
                    if matches!(
                        super::render::lookup_path(&row, path, &mut budget),
                        Ok(None)
                    ) =>
                {
                    consumed.extend(original.matches('\n').map(|_| (line, script.len())));
                }
                Segment::Literal(text) | Segment::Argument(text, _) => {
                    if budget.examine(text.len()).is_err() {
                        return false;
                    }
                    line += text.matches('\n').count();
                    script.push_str(text);
                }
                Segment::MatrixPath(original, path) => {
                    let value = match super::render::lookup_path(&row, path, &mut budget) {
                        Ok(Some(value)) => scalar_string(value),
                        Ok(None) => Some("".into()),
                        Err(_) => None,
                    };
                    // Leave just this executable dynamic. Other commands in
                    // the row can still yield definite findings.
                    let Some(text) = value.filter(|s| !s.contains("${{")) else {
                        if budget.examine(original.len()).is_err() {
                            return false;
                        }
                        line += original.matches('\n').count();
                        script.push_str(original);
                        continue;
                    };
                    if budget.examine(text.len() + 1).is_err() {
                        return false;
                    }
                    let first = line + 1;
                    for _ in text.matches('\n') {
                        line += 1;
                        inserted.push(line);
                    }
                    script.push_str(&text);
                    consumed.extend(original.matches('\n').map(|_| (line, script.len())));
                    labels.push((
                        first..=line + 1,
                        format!(" (matrix.{}={text:?})", path.join(".")),
                    ));
                }
            }
        }
        if labels.is_empty() {
            complete = false;
        } else if seen.insert(script.clone()) {
            segments::separate(
                &mut script,
                breaks,
                &mut labels,
                &mut inserted,
                &mut consumed,
            );
            emit(
                script,
                Variant {
                    multiple: false,
                    labels,
                    inserted,
                    consumed,
                },
            );
        }
    }
    complete
}

#[cfg(test)]
mod tests;

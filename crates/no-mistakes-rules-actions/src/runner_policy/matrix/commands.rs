use super::{
    expand_matrix_for_paths, parse_matrix_path, scalar_string, LookupBudget, Segment,
    MAX_LOOKUP_WORK,
};
use crate::run_scripts::{run_scripts, RunScript};
use crate::script_expressions::interpolated_expression_end;
use crate::script_expressions::StepRun;
use serde_yaml::{Mapping, Value};
use std::collections::BTreeSet;

#[derive(Default)]
pub(crate) struct Variant {
    pub(crate) label: String,
    // Each inserted newline continues the same source line as its interpolation.
    inserted: Vec<usize>,
}

impl Variant {
    pub(crate) fn remap(&self, step: Option<&StepRun>, script: &str) -> Option<StepRun> {
        let step = step.filter(|_| !self.inserted.is_empty())?;
        let lines = script
            .lines()
            .enumerate()
            .map(|(index, _)| {
                let original = index - self.inserted.partition_point(|line| *line <= index);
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
            let complete =
                !body.composite && job.is_some_and(|job| expand(job, &body, &mut variants));
            if !complete {
                // Let each policy apply its existing unanalyzable setting to unresolved commands.
                variants.push((body, Variant::default()));
            }
            variants
        })
}

fn segments(mut text: &str) -> Option<Vec<Segment<'_>>> {
    let mut parts = Vec::new();
    while let Some(start) = text.find("${{") {
        let inner = &text[start + 3..];
        let end = interpolated_expression_end(inner)?;
        if let Some(path) = parse_matrix_path(inner[..end].trim()) {
            parts.push(Segment::Literal(&text[..start]));
            parts.push(Segment::MatrixPath(path));
        } else {
            parts.push(Segment::Literal(&text[..start + 3 + end + 2]));
        }
        text = &inner[end + 2..];
    }
    parts.push(Segment::Literal(text));
    Some(parts)
}

fn expand(job: &Mapping, body: &RunScript, out: &mut Vec<(RunScript, Variant)>) -> bool {
    let Some(parts) = segments(&body.script) else {
        return false;
    };
    let paths: Vec<_> = parts
        .iter()
        .filter_map(|part| match part {
            Segment::MatrixPath(path) => Some(path.as_slice()),
            Segment::Literal(_) => None,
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
        let mut names = Vec::new();
        let mut inserted = Vec::new();
        let mut line = 0;
        for part in &parts {
            match part {
                Segment::Literal(text) => {
                    if budget.examine(text.len()).is_err() {
                        return false;
                    }
                    line += text.matches('\n').count();
                    script.push_str(text);
                }
                Segment::MatrixPath(path) => {
                    let value = match super::render::lookup_path(&row, path, &mut budget) {
                        Ok(Some(value)) => scalar_string(value),
                        Ok(None) => Some("".into()),
                        Err(_) => None,
                    };
                    let Some(text) =
                        value.filter(|s| budget.examine(s.len() + 1).is_ok() && !s.contains("${{"))
                    else {
                        complete = false;
                        names.clear();
                        break;
                    };
                    for _ in text.matches('\n') {
                        line += 1;
                        inserted.push(line);
                    }
                    script.push_str(&text);
                    names.push(format!("matrix.{}={text:?}", path.join(".")));
                }
            }
        }
        if !names.is_empty() && seen.insert(script.clone()) {
            let variant = format!(" ({})", names.join(", "));
            out.push((
                RunScript {
                    script,
                    ..body.clone()
                },
                Variant {
                    label: variant,
                    inserted,
                },
            ));
        }
    }
    complete
}

#[cfg(test)]
mod tests;

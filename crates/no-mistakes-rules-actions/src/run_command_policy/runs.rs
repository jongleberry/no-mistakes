use super::judge::{self, EnvState, Hit, HitKind};
use super::options::CompiledOptions;
use crate::run_scripts::RunScript;
use crate::runner_policy::matrix::commands::command_scripts;
use crate::script_expressions::{step_run_lines, StepRun};
use message::build_finding;
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, Unanalyzable};
use serde_yaml::Value;

mod env;
mod message;

pub fn check_parsed(
    rel: &str,
    source: &str,
    action: bool,
    value: &Value,
    compiled: &CompiledOptions,
    unanalyzable: Unanalyzable,
    rule_message: Option<&str>,
) -> AnalysisDiagnostics {
    let located = step_run_lines(source, action);
    let step_envs = env::workflow_steps(value, action);
    let mut diagnostics = AnalysisDiagnostics::default();
    let mut first_export = std::collections::BTreeMap::new();
    let mut seen = std::collections::BTreeSet::new();
    for (body, variant) in command_scripts(action, value) {
        let step_lines = located
            .iter()
            .find(|item| item.job == body.job && item.step == body.step);
        let expanded = variant.remap(step_lines, &body.script);
        let step_lines = expanded.as_ref().or(step_lines);
        // Variants of one step cannot export to one another, only to later steps.
        if variant.expanded() && env::exports(&body.script) {
            first_export.entry(body.job.clone()).or_insert(body.step);
        }
        let inherited = first_export
            .get(&body.job)
            .is_some_and(|step| *step < body.step);
        let step_env = step_envs.get(&(body.job.clone(), body.step));
        let state = step_env.map_or_else(EnvState::default, |env| {
            EnvState::new(env.names.clone(), env.unknown || inherited)
                .with_mapping_unknown(env.env_mapping_unknown)
        });
        let state = state.reading(!body.bourne);
        for hit in judge::scan_script_with_env(&body.script, compiled, &state) {
            let line = report_line(source, step_lines, &body.script, &hit);
            let place = location_label(&body) + variant.label(hit.line);
            let finding = build_finding(rel, line, Some(&place), &hit, rule_message);
            if variant.multiple && !seen.insert((finding.clone(), hit.is_unanalyzable())) {
                continue;
            }
            if hit.is_unanalyzable() {
                diagnostics.unanalyzable(unanalyzable, finding);
            } else {
                diagnostics.findings.push(finding);
            }
        }
    }
    diagnostics
}

pub fn check_shell_source(
    rel: &str,
    source: &str,
    compiled: &CompiledOptions,
    unanalyzable: Unanalyzable,
    rule_message: Option<&str>,
) -> AnalysisDiagnostics {
    let source = source.trim_start_matches('\u{feff}');
    let mut diagnostics = AnalysisDiagnostics::default();
    let mut hits = judge::scan_script_with_env(source, compiled, &EnvState::unknown_caller());
    // A file is not a step: the step that starts it can bound all of it at once.
    hits.retain(|hit| !matches!(hit.kind, HitKind::OverLimit { .. }));
    for hit in hits {
        let line = hit.line.max(1);
        let finding = build_finding(rel, line, None, &hit, rule_message);
        if hit.is_unanalyzable() {
            diagnostics.unanalyzable(unanalyzable, finding);
        } else {
            diagnostics.findings.push(finding);
        }
    }
    diagnostics
}

fn location_label(body: &RunScript) -> String {
    if body.composite {
        format!("composite step {}", body.step)
    } else {
        format!("job `{}` step {}", body.job, body.step)
    }
}

fn report_line(source: &str, located: Option<&StepRun>, script: &str, hit: &Hit) -> usize {
    let Some(located) = located.filter(|item| !item.lines.is_empty()) else {
        return fallback_flow_line(source, hit);
    };
    // YAML can strip blank lines after a literal block. Those lines do not
    // shift commands, so keep distinct locations even for repeated tokens.
    if located
        .lines
        .get(script.lines().count()..)
        .is_some_and(|extra| extra.iter().all(|(_, text)| text.trim().is_empty()))
    {
        return located
            .lines
            .get(hit.line.saturating_sub(1))
            .map(|(line, _)| *line)
            .unwrap_or(located.lines[0].0);
    }
    if let Some(needle) = hit.token() {
        if let Some((line, _)) = located.lines.iter().find(|(_, text)| text.contains(needle)) {
            return *line;
        }
    }
    located.lines[0].0
}

fn fallback_flow_line(source: &str, hit: &Hit) -> usize {
    let Some(needle) = hit.token() else {
        return 1;
    };
    source
        .lines()
        .enumerate()
        .find(|(_, line)| line.contains(needle) && line.contains("run"))
        .map(|(index, _)| index + 1)
        .unwrap_or(1)
}

#[cfg(test)]
mod basic_tests;
#[cfg(test)]
mod dynamic_gate_tests;
#[cfg(test)]
mod flags_tests;
#[cfg(test)]
mod inherited_env_tests;
#[cfg(test)]
mod matrix_tests;
#[cfg(test)]
mod tests;

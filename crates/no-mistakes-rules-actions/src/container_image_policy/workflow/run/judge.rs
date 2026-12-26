//! Apply Docker command facts in one run step.

use super::super::super::options::CompiledOptions;
use super::super::super::policy::{canonicalize_image, evaluate_image, finding};
use super::{docker, env};
use crate::script_expressions::StepRun;
use crate::shell_commands::{parse_script, RunStep};
use crate::yaml_document::Document;
use no_mistakes_rule_kernel::allow_usage::AuditContext;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use rustc_hash::FxHashSet;

pub(super) fn scan_step(
    document: &Document,
    step: &RunStep,
    located: &[StepRun],
    rel: &str,
    opts: &CompiledOptions,
    audit: AuditContext<'_>,
    diagnostics: &mut AnalysisDiagnostics,
    built: &mut FxHashSet<String>,
) -> bool {
    let Some(script) = parse_script(&step.script) else {
        if step.script.contains("docker") {
            unanalyzable(
                rel,
                step,
                located,
                step.script.as_str(),
                0,
                "script",
                "`run` script cannot be parsed as a POSIX shell command; cannot verify Docker image references.",
                audit,
                diagnostics,
            );
            return false;
        }
        return true;
    };
    let env = env::literal_env(document, step);
    let mut complete = true;
    for unread in &script.unread {
        if unread.value.text.contains("docker") {
            let offset = unread.value.offset(0);
            unanalyzable(
                rel,
                step,
                located,
                &step.script,
                offset,
                "command",
                "a nested shell command cannot be read; cannot verify Docker image references.",
                audit,
                diagnostics,
            );
            complete = false;
        }
    }
    for command in &script.commands {
        for fact in docker::facts(command, &step.text) {
            complete &= apply_fact(
                fact,
                step,
                &env,
                located,
                rel,
                opts,
                audit,
                diagnostics,
                built,
            );
        }
    }
    complete
}

fn apply_fact(
    fact: docker::Fact,
    step: &RunStep,
    env: &rustc_hash::FxHashMap<String, String>,
    located: &[StepRun],
    rel: &str,
    opts: &CompiledOptions,
    audit: AuditContext<'_>,
    diagnostics: &mut AnalysisDiagnostics,
    built: &mut FxHashSet<String>,
) -> bool {
    match fact {
        docker::Fact::Built(tags) => {
            built.extend(tags.iter().map(|tag| canonicalize_image(&tag.text)));
            true
        }
        docker::Fact::Unknown { option, offset } => {
            unanalyzable(
                rel,
                step,
                located,
                &step.script,
                offset,
                &option,
                &format!(
                    "a Docker option `{option}` cannot be read; cannot verify the image reference. Write the command with known literal options."
                ),
                audit,
                diagnostics,
            );
            false
        }
        docker::Fact::Use(image) => {
            let written = image.reference.text;
            let resolved = env::resolve_shell(&written, env);
            let line = source_line(
                located,
                step,
                &step.script,
                script_line(&step.script, image.reference.offset),
                &written,
            );
            let context = format!("`run` step {}", image.kind);
            let local = !image.pull_always
                && (built.contains(&canonicalize_image(&written))
                    || resolved
                        .as_ref()
                        .is_ok_and(|image| built.contains(&canonicalize_image(image))));
            if local {
                return true;
            }
            match resolved {
                Ok(image) => {
                    evaluate_image(rel, line, &context, &image, opts, diagnostics, audit);
                    true
                }
                Err(()) => {
                    let item = finding(
                        rel,
                        line,
                        "unanalyzable",
                        format!(
                            "{context} image `{written}` cannot be resolved from literal workflow, job, or step env; cannot verify registry or digest."
                        ),
                    );
                    diagnostics.unanalyzable(audit.unanalyzable, item);
                    false
                }
            }
        }
    }
}

fn unanalyzable(
    rel: &str,
    step: &RunStep,
    located: &[StepRun],
    script: &str,
    offset: usize,
    token: &str,
    detail: &str,
    audit: AuditContext<'_>,
    diagnostics: &mut AnalysisDiagnostics,
) {
    let line = source_line(located, step, script, script_line(script, offset), token);
    diagnostics.unanalyzable(
        audit.unanalyzable,
        finding(rel, line, "unanalyzable", detail.to_owned()),
    );
}

fn script_line(script: &str, offset: usize) -> usize {
    script.as_bytes()[..offset.min(script.len())]
        .iter()
        .filter(|byte| **byte == b'\n')
        .count()
        + 1
}

fn source_line(
    located: &[StepRun],
    step: &RunStep,
    script: &str,
    script_line: usize,
    token: &str,
) -> usize {
    let Some(located) = located
        .iter()
        .find(|item| item.job == step.job && item.step == step.step + 1 && !item.lines.is_empty())
    else {
        return 1;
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

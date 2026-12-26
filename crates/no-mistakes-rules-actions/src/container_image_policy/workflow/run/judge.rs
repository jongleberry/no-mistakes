//! Apply Docker command facts in one run step.

use super::super::super::options::CompiledOptions;
use super::super::super::policy::finding;
use super::built::{BuildCertainty, BuiltImages};
use super::{docker, env, step_definitely_runs};
use crate::script_expressions::StepRun;
use crate::shell_commands::{parse_script, Command, RunStep};
use crate::yaml_document::Document;
use no_mistakes_rule_kernel::allow_usage::AuditContext;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use rustc_hash::FxHashMap;

mod lines;
mod use_image;

pub(super) struct ScanContext<'a> {
    pub document: &'a Document,
    pub located: &'a [StepRun],
    pub rel: &'a str,
    pub opts: &'a CompiledOptions,
    pub audit: AuditContext<'a>,
}

pub(super) fn scan_step(
    context: &ScanContext<'_>,
    step: &RunStep,
    diagnostics: &mut AnalysisDiagnostics,
    built: &mut BuiltImages,
) -> bool {
    let Some(script) = parse_script(&step.script) else {
        if step.script.contains("docker") {
            unanalyzable(
                context,
                step,
                step.script.as_str(),
                0,
                "script",
                "`run` script cannot be parsed as a POSIX shell command; cannot verify Docker image references.",
                diagnostics,
            );
            return false;
        }
        return true;
    };
    let env = env::literal_env(context.document, step);
    let step_certain = step_definitely_runs(context.document, step.step_node);
    let mut complete = true;
    for unread in &script.unread {
        if unread.value.text.contains("docker") {
            let offset = unread.value.offset(0);
            unanalyzable(
                context,
                step,
                &step.script,
                offset,
                "command",
                "a nested shell command cannot be read; cannot verify Docker image references.",
                diagnostics,
            );
            complete = false;
        }
    }
    for command in &script.commands {
        let before = command.range.as_ref().map_or_else(
            || command.words.first().map_or(usize::MAX, |word| word.offset),
            |range| range.start,
        );
        let effective = env::apply_shell_assignments(
            &env,
            &script.assignments,
            &script.commands,
            before,
            &scope_chain(&script.commands, command.parent),
            &step.text,
        );
        let process_env = env::command_environment(&effective, command, &step.text);
        let certainty = if !command_definitely_runs(&script.commands, command) {
            BuildCertainty::Uncertain
        } else if step_certain {
            BuildCertainty::Certain
        } else {
            BuildCertainty::SameStep(step.step_node)
        };
        for fact in docker::facts(command, &step.text, &effective, &process_env) {
            complete &= apply_fact(
                context,
                fact,
                step,
                &effective,
                diagnostics,
                built,
                certainty,
            );
        }
    }
    complete
}

fn scope_chain(commands: &[Command], parent: Option<usize>) -> Vec<Option<usize>> {
    let mut chain = vec![parent];
    let mut current = parent;
    while let Some(index) = current {
        current = commands.get(index).and_then(|command| command.parent);
        chain.push(current);
    }
    chain.reverse();
    chain
}

fn command_definitely_runs(commands: &[Command], command: &Command) -> bool {
    if !command.definitely_runs {
        return false;
    }
    let mut parent = command.parent;
    while let Some(index) = parent {
        let Some(command) = commands.get(index) else {
            return false;
        };
        if !command.definitely_runs {
            return false;
        }
        parent = command.parent;
    }
    true
}

fn apply_fact(
    context: &ScanContext<'_>,
    fact: docker::Fact,
    step: &RunStep,
    env: &FxHashMap<String, String>,
    diagnostics: &mut AnalysisDiagnostics,
    built: &mut BuiltImages,
    certainty: BuildCertainty,
) -> bool {
    match fact {
        docker::Fact::Built { tags, target } => {
            for tag in tags {
                if let Ok(resolved) = env::resolve_shell(&tag.text, env) {
                    if !resolved.contains("${{") {
                        if let Some(key) = docker::built_image_key(&target, &resolved) {
                            built.insert(key, certainty);
                        }
                    }
                }
            }
            true
        }
        docker::Fact::Unknown { option, offset } => {
            unanalyzable(
                context,
                step,
                &step.script,
                offset,
                &option,
                &format!(
                    "a Docker option `{option}` cannot be read; cannot verify the image reference. Write the command with known literal options."
                ),
                diagnostics,
            );
            false
        }
        docker::Fact::Use(image) => use_image::apply(context, image, step, env, diagnostics, built),
    }
}

fn unanalyzable(
    context: &ScanContext<'_>,
    step: &RunStep,
    script: &str,
    offset: usize,
    token: &str,
    detail: &str,
    diagnostics: &mut AnalysisDiagnostics,
) {
    let line = lines::source_line(
        context.located,
        step,
        script,
        lines::script_line(script, offset),
        token,
    );
    diagnostics.unanalyzable(
        context.audit.unanalyzable,
        finding(context.rel, line, "unanalyzable", detail.to_owned()),
    );
}

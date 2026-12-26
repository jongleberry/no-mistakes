//! Apply Docker command facts in one run step.

use super::super::super::options::CompiledOptions;
use super::built::{BuildCertainty, BuiltImages};
use super::{docker, env, execution_scope, nested_step_definitely_runs, shell_env, ExportedEnv};
use crate::script_expressions::StepRun;
use crate::shell_commands::{parse_script, RunStep};
use crate::yaml_document::Document;
use no_mistakes_rule_kernel::allow_usage::AuditContext;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use rustc_hash::FxHashMap;

mod apply;
mod certainty;
mod collect_builds;
mod lines;
mod local_images;
mod pipeline_builds;
mod use_image;

use apply::{apply_fact, unanalyzable};
use certainty::{command_backgrounded, command_definitely_runs, command_failure_may_be_tolerated};
pub(super) use collect_builds::collect_builds;
use local_images::{built_keys, insert_built};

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
    exported: &mut ExportedEnv,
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
    let mut env = env::literal_env(context.document, step);
    exported.invalidate(&mut env);
    let step_certain = nested_step_definitely_runs(
        context.document,
        step.step_node,
        step.parallel_definitely_runs,
    );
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
    let mut pipeline_builds = pipeline_builds::PipelineBuilds::default();
    let mut visit = |command_index: usize, effective: &FxHashMap<String, String>| {
        let command = &script.commands[command_index];
        pipeline_builds.promote_before(built, command_start(command));
        let deferred = execution_scope::nested_under_trap(&script.commands, command);
        let certainty = if deferred
            || command_backgrounded(&script.commands, command)
            || command_failure_may_be_tolerated(&script.commands, command)
            || !command_definitely_runs(&script.commands, command)
        {
            BuildCertainty::Uncertain
        } else if step_certain {
            BuildCertainty::Certain
        } else {
            BuildCertainty::SameStep(step.step_node)
        };
        let remote = execution_scope::nested_under_ssh(&script.commands, command)
            || execution_scope::nested_under_container_command(&script.commands, command);
        for fact in docker::facts(command, &step.text, effective) {
            let fact = if remote {
                execution_scope::fact_with_unknown_target(fact)
            } else {
                fact
            };
            if let Some(pipeline) = command.pipeline {
                match &fact {
                    docker::Fact::Built {
                        tags,
                        target,
                        uncertain_output,
                    } => {
                        insert_built(tags, target, effective, built, BuildCertainty::Uncertain);
                        if !uncertain_output && certainty != BuildCertainty::Uncertain {
                            let keys = built_keys(tags, target, effective);
                            pipeline_builds.defer(pipeline.end, keys, certainty);
                        }
                        continue;
                    }
                    docker::Fact::Removed { references, target } => {
                        let keys = built_keys(references, target, effective);
                        pipeline_builds.remove(pipeline.end, &keys, keys.len() != references.len());
                    }
                    _ => {}
                }
            }
            complete &= apply_fact(
                context,
                fact,
                step,
                effective,
                diagnostics,
                built,
                certainty,
            );
        }
    };
    shell_env::analyze(
        &env,
        &script.assignments,
        &script.commands,
        &step.text,
        &mut visit,
    );
    pipeline_builds.promote_before(built, usize::MAX);
    exported.record(&script.env_writes);
    complete
}

fn command_start(command: &crate::shell_commands::Command) -> usize {
    command.range.as_ref().map_or_else(
        || command.words.first().map_or(usize::MAX, |word| word.offset),
        |range| range.start,
    )
}

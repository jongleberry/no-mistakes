//! Apply Docker command facts in one run step.

use super::super::super::options::CompiledOptions;
use super::built::{BuildCertainty, BuiltImages};
use super::{
    docker, env, execution_scope, nested_step_definitely_runs, shell_env, step_success_correlated,
    ExportedEnv,
};
use crate::script_expressions::StepRun;
use crate::shell_commands::{parse_script, RunStep};
use crate::yaml_document::Document;
use no_mistakes_rule_kernel::allow_usage::AuditContext;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use rustc_hash::FxHashMap;

mod apply;
mod certainty;
mod collect_builds;
mod context_use;
mod function_shadows;
mod lines;
mod local_images;
mod pipeline_builds;
mod proofs;
mod unread;
mod use_image;

use apply::{apply_fact, unanalyzable};
use certainty::{
    command_backgrounded, command_definitely_runs, command_failure_may_be_tolerated, command_start,
    command_timeout_wrapped, final_pipeline_command, shell_mode, ShellOptionStates,
};
pub(super) use collect_builds::collect_builds;
use local_images::{built_keys, insert_built};
use proofs::record_and_proof;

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
    let line_index = lines::LineIndex::new(context.located, step, &step.script);
    let Some(script) = parse_script(&step.script) else {
        if step.script.contains("docker") {
            unanalyzable(
                context,
                &line_index,
                0,
                "script",
                "`run` script cannot be parsed as a POSIX shell command; cannot verify Docker image references.",
                diagnostics,
            );
            return false;
        }
        return true;
    };
    let mut expression_env = env::literal_env(context.document, step);
    exported.invalidate(&mut expression_env);
    let step_certain = nested_step_definitely_runs(
        context.document,
        step.step_node,
        step.parallel_definitely_runs,
    );
    let success_correlated = step_success_correlated(context.document, step.step_node);
    let mut complete = unread::report(context, &script, &line_index, diagnostics);
    let expanded_scripts = unread::ExpandedScripts::new(&script);
    let mut pipeline_builds = pipeline_builds::PipelineBuilds::default();
    let shell_options = ShellOptionStates::new(&script.commands);
    let context_uses =
        context_use::ContextUseStates::new(&script.commands, &step.text, &expression_env);
    let docker_shadowing = function_shadows::DockerShadowing::new(&script.functions);
    let mut and_builds: FxHashMap<String, Vec<std::ops::Range<usize>>> = FxHashMap::default();
    let mut visit = |command_index: usize, effective: &FxHashMap<String, String>| {
        let command = &script.commands[command_index];
        if expanded_scripts.contains(&script.commands, command) {
            return;
        }
        pipeline_builds.promote_before(built, command_start(command));
        let deferred = execution_scope::nested_under_trap(&script.commands, command);
        let (errexit, pipefail) = shell_mode(
            &script.commands,
            command,
            (step.errexit, step.pipefail),
            shell_options.pipefail_before(command_index),
        );
        let failure_without_pipefail =
            command.pipeline.is_some() && !final_pipeline_command(command) && !pipefail;
        let certainty = if deferred
            || command_backgrounded(&script.commands, command)
            || command_failure_may_be_tolerated(&script.commands, command)
            || !command_definitely_runs(&script.commands, command)
            || !errexit
            || shell_options.disables_errexit_before(command_index)
            || failure_without_pipefail
            || command.in_command_substitution
            || command.in_process_substitution
            || command_timeout_wrapped(&script.commands, command)
        {
            BuildCertainty::Uncertain
        } else if step_certain {
            BuildCertainty::Certain
        } else {
            BuildCertainty::SameStep(step.step_node)
        };
        let remote = execution_scope::nested_under_ssh(&script.commands, command)
            || execution_scope::nested_under_container_command(&script.commands, command);
        let shadowed = docker_shadowing.shadows(command_start(command));
        for fact in docker::facts(command, &step.text, effective, shadowed) {
            let fact = if remote {
                execution_scope::fact_with_unknown_target(fact)
            } else {
                fact
            };
            let fact = if context_uses.before(command_index) {
                docker::fact_with_unknown_default_context(fact)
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
                        insert_built(
                            tags,
                            target,
                            effective,
                            &expression_env,
                            built,
                            BuildCertainty::Uncertain,
                        );
                        if !uncertain_output && certainty != BuildCertainty::Uncertain {
                            let keys = built_keys(tags, target, effective, &expression_env);
                            pipeline_builds.defer(pipeline.end, keys, certainty);
                        }
                        continue;
                    }
                    docker::Fact::Removed {
                        references,
                        target,
                        unreadable,
                    } => {
                        let keys = built_keys(references, target, effective, &expression_env);
                        pipeline_builds.remove(
                            pipeline.end,
                            &keys,
                            *unreadable || keys.len() != references.len(),
                        );
                    }
                    docker::Fact::Pruned { target } => {
                        pipeline_builds.prune(pipeline.end, target);
                    }
                    _ => {}
                }
            }
            record_and_proof(&fact, command, effective, &expression_env, &mut and_builds);
            let scan = use_image::CommandScan {
                context,
                step,
                env: effective,
                expression_env: &expression_env,
                success_correlated,
                command,
                lines: &line_index,
                proofs: &and_builds,
            };
            complete &= apply_fact(fact, &scan, diagnostics, built, certainty);
        }
    };
    shell_env::analyze(
        &expression_env,
        &script.assignments,
        &script.commands,
        &step.text,
        &mut visit,
    );
    pipeline_builds.promote_before(built, usize::MAX);
    exported.record(&script.env_writes);
    if context_uses.any() {
        exported.invalidate_docker_context();
    }
    complete
}

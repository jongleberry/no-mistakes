//! Collect the local tags a run step may build, without judging its uses.

use super::super::built::{BuildCertainty, BuiltImages};
use super::super::{docker, env, execution_scope, shell_env};
use super::local_images::insert_built;
use super::ScanContext;
use crate::shell_commands::{parse_script, RunStep};
use rustc_hash::FxHashMap;

/// Add every build as uncertain and return whether the step may remove an image.
pub(in crate::container_image_policy::workflow::run) fn collect_builds(
    context: &ScanContext<'_>,
    step: &RunStep,
    built: &mut BuiltImages,
) -> bool {
    if step.noexec {
        return false;
    }
    let Some(script) = parse_script(&step.script) else {
        return false;
    };
    let env = env::literal_env(context.document, step);
    let expanded_scripts = super::unread::ExpandedScripts::new(&script);
    let termination = super::certainty::TerminationStates::new(&script.commands, &script.functions);
    let docker_shadowing = super::function_shadows::DockerShadowing::new(&script.functions);
    let mut removal = false;
    let mut visit = |command_index: usize, effective: &FxHashMap<String, String>| {
        let command = &script.commands[command_index];
        if expanded_scripts.contains(&script.commands, command)
            || termination.unreachable_before(&script.commands, command_index)
        {
            return;
        }
        let remote = execution_scope::nested_under_ssh(&script.commands, command);
        let shadowed = docker_shadowing.shadows(super::certainty::command_start(command));
        for fact in docker::facts(command, &step.text, effective, shadowed) {
            let fact = if remote {
                execution_scope::fact_with_unknown_target(fact)
            } else {
                fact
            };
            match fact {
                docker::Fact::Built { tags, target, .. } => {
                    insert_built(
                        &tags,
                        &target,
                        effective,
                        &env,
                        built,
                        BuildCertainty::Uncertain,
                    );
                }
                docker::Fact::Removed { .. } | docker::Fact::Pruned { .. } => removal = true,
                _ => {}
            }
        }
    };
    shell_env::analyze(
        &env,
        &script.assignments,
        &script.commands,
        &step.text,
        &termination,
        &mut visit,
    );
    removal
}

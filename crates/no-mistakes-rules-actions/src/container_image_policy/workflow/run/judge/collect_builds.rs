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
    let Some(script) = parse_script(&step.script) else {
        return false;
    };
    let env = env::literal_env(context.document, step);
    let mut removal = false;
    let mut visit = |command_index: usize, effective: &FxHashMap<String, String>| {
        let command = &script.commands[command_index];
        let remote = execution_scope::nested_under_ssh(&script.commands, command);
        for fact in docker::facts(command, &step.text, effective) {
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
                docker::Fact::Removed { .. } => removal = true,
                _ => {}
            }
        }
    };
    shell_env::analyze(
        &env,
        &script.assignments,
        &script.commands,
        &step.text,
        &mut visit,
    );
    removal
}

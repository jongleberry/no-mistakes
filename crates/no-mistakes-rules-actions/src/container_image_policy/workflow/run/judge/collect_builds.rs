//! Collect the local tags a run step may build, without judging its uses.

use super::super::built::{BuildCertainty, BuiltImages};
use super::super::{docker, env, shell_env};
use super::{insert_built, ScanContext};
use crate::shell_commands::{parse_script, RunStep};
use rustc_hash::FxHashMap;

pub(in crate::container_image_policy::workflow::run) fn collect_builds(
    context: &ScanContext<'_>,
    step: &RunStep,
    built: &mut BuiltImages,
) {
    let Some(script) = parse_script(&step.script) else {
        return;
    };
    let env = env::literal_env(context.document, step);
    let mut visit = |command_index: usize, effective: &FxHashMap<String, String>| {
        let command = &script.commands[command_index];
        for fact in docker::facts(command, &step.text, effective) {
            if let docker::Fact::Built { tags, target, .. } = fact {
                insert_built(&tags, &target, effective, built, BuildCertainty::Uncertain);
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
}

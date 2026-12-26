//! Build and run events ordered as workflow steps.

use super::action_builds::{ActionBuild, ActionBuildOutput};
use super::{built, docker, env, identity, judge, nested_step_definitely_runs, ExportedEnv};
use crate::shell_commands::RunStep;
use crate::yaml_document::Document;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;

pub(super) enum Event {
    Run(RunStep),
    Build(ActionBuild),
}

impl Event {
    pub(super) fn step(&self) -> usize {
        match self {
            Self::Run(step) => step.step,
            Self::Build(build) => build.step,
        }
    }

    pub(super) fn parallel_group(&self) -> Option<usize> {
        match self {
            Self::Run(step) => step.parallel_group,
            Self::Build(build) => build.parallel_group,
        }
    }
}

pub(super) fn scan_event(
    context: &judge::ScanContext<'_>,
    event: &Event,
    diagnostics: &mut AnalysisDiagnostics,
    built: &mut built::BuiltImages,
    exported: &mut ExportedEnv,
) -> bool {
    match event {
        Event::Build(action_build) => {
            let certainty = if action_build.output == ActionBuildOutput::Uncertain {
                built::BuildCertainty::Uncertain
            } else if nested_step_definitely_runs(
                context.document,
                action_build.step_node,
                action_build.parallel_definitely_runs,
            ) {
                built::BuildCertainty::Certain
            } else {
                built::BuildCertainty::Uncertain
            };
            insert_action_build(
                context.document,
                action_build,
                built,
                certainty,
                Some(exported),
            );
            true
        }
        Event::Run(step) => judge::scan_step(context, step, diagnostics, built, exported),
    }
}

pub(super) fn insert_action_build(
    document: &Document,
    action_build: &ActionBuild,
    built: &mut built::BuiltImages,
    certainty: built::BuildCertainty,
    exported: Option<&ExportedEnv>,
) {
    let mut target_env = env::literal_env_parts(
        document,
        action_build.root,
        action_build.job_node,
        action_build.step_node,
    );
    if let Some(exported) = exported {
        exported.invalidate(&mut target_env);
    }
    let target = docker::target_from_environment(&target_env);
    for tag in &action_build.tags {
        let Ok(identity) = identity::expression_identity(tag, &target_env) else {
            continue;
        };
        if let Some(key) = docker::built_image_key(&target, &identity) {
            built.insert(key, certainty);
        }
    }
}

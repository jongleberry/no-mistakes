//! Apply one Docker fact to local-image state and diagnostics.

use super::super::super::super::policy::finding;
use super::super::built::{BuildCertainty, BuiltImages};
use super::{docker, local_images, use_image, ScanContext};
use crate::shell_commands::RunStep;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use use_image::CommandScan;

pub(super) fn apply_fact(
    fact: docker::Fact,
    scan: &CommandScan<'_, '_>,
    diagnostics: &mut AnalysisDiagnostics,
    built: &mut BuiltImages,
    certainty: BuildCertainty,
) -> bool {
    let context = scan.context;
    let step = scan.step;
    let env = scan.env;
    let expression_env = scan.expression_env;
    match fact {
        docker::Fact::Built {
            tags,
            target,
            uncertain_output,
        } => {
            let certainty = if uncertain_output {
                BuildCertainty::Uncertain
            } else {
                certainty
            };
            local_images::insert_built(&tags, &target, env, expression_env, built, certainty);
            true
        }
        docker::Fact::Removed {
            references,
            target,
            unreadable,
        } => {
            local_images::remove_built(
                &references,
                &target,
                env,
                expression_env,
                built,
                certainty,
                unreadable,
            );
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
        docker::Fact::Use(image) => use_image::apply(image, scan, diagnostics, built),
    }
}

pub(super) fn unanalyzable(
    context: &ScanContext<'_>,
    step: &RunStep,
    script: &str,
    offset: usize,
    token: &str,
    detail: &str,
    diagnostics: &mut AnalysisDiagnostics,
) {
    let line = super::lines::source_line(
        context.located,
        step,
        script,
        super::lines::script_line(script, offset),
        token,
    );
    diagnostics.unanalyzable(
        context.audit.unanalyzable,
        finding(context.rel, line, "unanalyzable", detail.to_owned()),
    );
}

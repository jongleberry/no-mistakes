//! Apply one Docker fact to local-image state and diagnostics.

use super::super::super::super::policy::finding;
use super::super::built::{BuildCertainty, BuiltImages};
use super::{docker, local_images, use_image, ScanContext};
use crate::shell_commands::RunStep;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use rustc_hash::FxHashMap;

pub(super) fn apply_fact(
    context: &ScanContext<'_>,
    fact: docker::Fact,
    step: &RunStep,
    env: &FxHashMap<String, String>,
    diagnostics: &mut AnalysisDiagnostics,
    built: &mut BuiltImages,
    certainty: BuildCertainty,
) -> bool {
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
            local_images::insert_built(&tags, &target, env, built, certainty);
            true
        }
        docker::Fact::Removed { references, target } => {
            local_images::remove_built(&references, &target, env, built, certainty);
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

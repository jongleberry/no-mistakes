//! Apply one Docker fact to local-image state and diagnostics.

use super::super::super::super::policy::finding;
use super::super::built::{BuildCertainty, BuiltImages};
use super::{docker, local_images, use_image, ScanContext};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use use_image::CommandScan;

pub(super) fn apply_fact(
    fact: docker::Fact,
    scan: &CommandScan<'_, '_, '_>,
    diagnostics: &mut AnalysisDiagnostics,
    built: &mut BuiltImages,
    certainty: BuildCertainty,
) -> bool {
    let context = scan.context;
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
        docker::Fact::Pruned { target } => {
            if let Some(key) = target.key() {
                built.invalidate_target(&format!("{key}\u{0}"));
            } else {
                built.invalidate_all();
            }
            true
        }
        docker::Fact::Shadowed { offset } => {
            unanalyzable(
                context,
                scan.lines,
                offset,
                "docker",
                "a shell function named `docker` may shadow the Docker executable; cannot verify whether this invocation uses Docker. Use `command docker` or another explicit executable lookup.",
                diagnostics,
            );
            false
        }
        docker::Fact::Unknown { option, offset } => {
            unanalyzable(
                context,
                scan.lines,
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
    line_index: &super::lines::LineIndex<'_>,
    offset: usize,
    token: &str,
    detail: &str,
    diagnostics: &mut AnalysisDiagnostics,
) {
    let line = line_index.source_line(line_index.script_line(offset), token);
    diagnostics.unanalyzable(
        context.audit.unanalyzable,
        finding(context.rel, line, "unanalyzable", detail.to_owned()),
    );
}

//! Judge one Docker image use against local-build and registry facts.

use super::super::built::{BuildCertainty, BuiltImages};
use super::super::{docker, env};
use super::{lines, ScanContext};
use crate::container_image_policy::options::CompiledOptions;
use crate::container_image_policy::policy::{evaluate_image, finding, registry_allowed};
use crate::shell_commands::RunStep;
use crate::yaml_images::is_sha256_pinned;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use rustc_hash::FxHashMap;

pub(super) fn apply(
    context: &ScanContext<'_>,
    image: docker::ImageUse,
    step: &RunStep,
    env: &FxHashMap<String, String>,
    diagnostics: &mut AnalysisDiagnostics,
    built: &BuiltImages,
) -> bool {
    let written = image.reference.text;
    let resolved = env::resolve_shell(&written, env);
    let line = lines::source_line(
        context.located,
        step,
        &step.script,
        lines::script_line(&step.script, image.reference.offset),
        &written,
    );
    let context_name = format!("`run` step {}", image.kind);
    let target = &image.target;
    let identity = super::super::identity::shell_identity(&written, env).ok();
    let local = local_presence(target, identity.as_deref(), built, step.step_node);
    if !image.pull_always && local == Some(BuildCertainty::Certain) {
        return true;
    }
    let uncertain = !image.pull_always && local == Some(BuildCertainty::Uncertain);
    match resolved {
        Ok(image) => {
            if uncertain && !compliant(&image, context.opts) {
                let item = finding(
                    context.rel,
                    line,
                    "unanalyzable",
                    format!(
                        "{context_name} image `{image}` may be local only if an earlier conditional or otherwise uncertain Docker build or tag command runs; cannot verify whether registry or digest policy applies. Make the build and its local output unconditional and statically readable, or use an allowed pinned image."
                    ),
                );
                diagnostics.unanalyzable(context.audit.unanalyzable, item);
                return false;
            }
            evaluate_image(
                context.rel,
                line,
                &context_name,
                &image,
                context.opts,
                diagnostics,
                context.audit,
            );
            true
        }
        Err(()) => {
            let item = finding(
                context.rel,
                line,
                "unanalyzable",
                format!(
                    "{context_name} image `{written}` cannot be resolved from literal workflow, job, step, or shell env; cannot verify registry or digest."
                ),
            );
            diagnostics.unanalyzable(context.audit.unanalyzable, item);
            false
        }
    }
}

fn local_presence(
    target: &docker::DockerTarget,
    identity: Option<&str>,
    built: &BuiltImages,
    current_step: usize,
) -> Option<BuildCertainty> {
    let key = identity.and_then(|reference| docker::built_image_key(target, reference))?;
    built.presence(&key, current_step)
}

fn compliant(image: &str, opts: &CompiledOptions) -> bool {
    registry_allowed(image, &opts.allowed_registries)
        && (!opts.require_digest || is_sha256_pinned(image))
}

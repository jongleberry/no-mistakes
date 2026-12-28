//! Judge one Docker image use against local-build and registry facts.

use super::super::built::{BuildCertainty, BuiltImages};
use super::super::{docker, env};
use super::{lines, ScanContext};
use crate::container_image_policy::options::CompiledOptions;
use crate::container_image_policy::policy::{
    allow_expression, evaluate_image, finding, registry_allowed,
};
use crate::shell_commands::{Command, RunStep};
use crate::yaml_images::is_sha256_pinned;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use rustc_hash::FxHashMap;

pub(super) struct CommandScan<'a, 'b, 'lines> {
    pub context: &'a ScanContext<'b>,
    pub step: &'a RunStep,
    pub env: &'a FxHashMap<String, String>,
    pub expression_env: &'a FxHashMap<String, String>,
    pub success_correlated: bool,
    pub command: &'a Command,
    pub execution_unknown: bool,
    pub lines: &'lines lines::LineIndex<'b>,
    pub proofs: &'a FxHashMap<String, Vec<std::ops::Range<usize>>>,
}

pub(super) fn apply(
    image: docker::ImageUse,
    scan: &CommandScan<'_, '_, '_>,
    diagnostics: &mut AnalysisDiagnostics,
    built: &BuiltImages,
) -> bool {
    let context = scan.context;
    let step = scan.step;
    let env = scan.env;
    let expression_env = scan.expression_env;
    let success_correlated = scan.success_correlated;
    let command = scan.command;
    let proofs = scan.proofs;
    let written = image.reference.text.as_str();
    let resolved = match image.reference.identity.as_deref() {
        Some(split) => Ok(split.to_owned()),
        None => env::resolve_shell(written, env),
    };
    let line = scan
        .lines
        .source_line(scan.lines.script_line(image.reference.offset), written);
    let context_name = format!("`run` step {}", image.kind);
    if scan.execution_unknown {
        let item = finding(
            context.rel,
            line,
            "unanalyzable",
            format!(
                "{context_name} image `{written}` may not execute because a runtime `set -n` or `set -o noexec` state cannot be established; cannot verify registry or digest policy. Make the shell option state statically readable."
            ),
        );
        diagnostics.unanalyzable(context.audit.unanalyzable, item);
        return false;
    }
    let target = &image.target;
    let identity =
        super::super::identity::reference_identity(&image.reference, env, expression_env).ok();
    let mut local = local_presence(
        target,
        identity.as_deref(),
        built,
        step.step_node,
        success_correlated,
    );
    if local == Some(BuildCertainty::Uncertain)
        && identity
            .as_deref()
            .and_then(|reference| docker::built_image_key(target, reference))
            .and_then(|key| proofs.get(&key))
            .is_some_and(|ranges| {
                ranges
                    .iter()
                    .any(|range| command.and_dependencies.contains(range))
            })
    {
        local = Some(BuildCertainty::Certain);
    }
    if !image.pull_always && local == Some(BuildCertainty::Certain) {
        return true;
    }
    let uncertain = !image.pull_always && local == Some(BuildCertainty::Uncertain);
    match resolved {
        Ok(image) => {
            if uncertain && allow_expression(&image, context.opts, context.audit) {
                return true;
            }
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
    success_correlated: bool,
) -> Option<BuildCertainty> {
    let reference = identity?;
    let key = docker::built_image_key(target, reference)?;
    built.presence_across_unknown_targets(
        &key,
        &docker::local_image_key(reference),
        current_step,
        success_correlated,
    )
}

fn compliant(image: &str, opts: &CompiledOptions) -> bool {
    registry_allowed(image, &opts.allowed_registries)
        && (!opts.require_digest || is_sha256_pinned(image))
}

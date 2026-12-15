use super::format::{missing_finding, unanalyzable_finding};
use super::judge::{judge_arguments, CallDelayArgs, DelayVerdict};
use super::matching::{candidate_targets, SiteTargetClassification};
use super::options::Target;
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, Unanalyzable};
use no_mistakes_ts_facts::extract::{ImportedBinding, InvocationKind};
use std::path::Path;

pub struct Call<'a> {
    pub source_callee: &'a str,
    pub line: u32,
    pub invocation: InvocationKind,
    pub unknown: bool,
    pub imports: &'a [ImportedBinding],
    pub file: &'a Path,
    pub args: CallDelayArgs<'a>,
}
pub struct Rule<'a> {
    pub root: &'a Path,
    pub prefix: Option<&'a str>,
    pub policy: Unanalyzable,
    pub targets: &'a [Target],
}
impl<'a> Rule<'a> {
    pub fn evaluate(
        &self,
        site: Call<'_>,
        classified: SiteTargetClassification<'a>,
        local_export: impl FnOnce() -> bool,
        diagnostics: &mut AnalysisDiagnostics,
    ) {
        let Self {
            root,
            prefix,
            policy,
            targets,
        } = *self;
        let file = site.file;
        let call_args = &site.args;
        if !site.unknown {
            if !classified.matched.is_empty() && !classified.has_unconfigured {
                for target in &classified.matched {
                    match judge_arguments(call_args, target) {
                        DelayVerdict::Valid => {}
                        DelayVerdict::Missing(detail) => {
                            diagnostics
                                .findings
                                .push(missing_finding(root, prefix, file, &site, target, &detail));
                        }
                        DelayVerdict::Unanalyzable(detail) => {
                            let finding = unanalyzable_finding(
                                root,
                                prefix,
                                file,
                                site.line,
                                Some(site.source_callee),
                                &detail,
                            );
                            diagnostics.unanalyzable(policy, finding);
                        }
                    }
                }
                return;
            }
            if !classified.matched.is_empty() {
                let detail = format!(
                    "callee `{}` resolves to both configured and unconfigured rate-limit targets",
                    site.source_callee
                );
                let finding = unanalyzable_finding(
                    root,
                    prefix,
                    file,
                    site.line,
                    Some(site.source_callee),
                    &detail,
                );
                diagnostics.unanalyzable(policy, finding);
                return;
            }
            if !local_export() {
                return;
            }
        }
        let mut suspect = classified.matched;
        for target in candidate_targets(targets, site.source_callee, site.imports) {
            if !suspect
                .iter()
                .any(|existing| std::ptr::eq(*existing, target))
            {
                suspect.push(target);
            }
        }
        let check_targets: &[Target] = if !suspect.is_empty() {
            &[]
        } else if site.invocation == InvocationKind::Construct && call_args.call_derived_construct {
            targets
        } else {
            return;
        };
        let all_valid = if !suspect.is_empty() {
            suspect
                .iter()
                .all(|target| matches!(judge_arguments(call_args, target), DelayVerdict::Valid))
        } else {
            check_targets
                .iter()
                .all(|target| matches!(judge_arguments(call_args, target), DelayVerdict::Valid))
        };
        if !all_valid {
            let detail = format!(
                "callee `{}` could not be resolved to determine whether it is a configured rate-limit error",
                site.source_callee
            );
            let finding = unanalyzable_finding(
                root,
                prefix,
                file,
                site.line,
                Some(site.source_callee),
                &detail,
            );
            diagnostics.unanalyzable(policy, finding);
        }
    }
}

use super::options::CompiledOptions;
use super::yaml::{finding, is_expression, timeout_minutes};
use super::GITHUB_MAX_MINUTES;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use serde_yaml::Mapping;
use std::collections::BTreeSet;

pub struct DynamicCtx<'a> {
    pub rel: &'a str,
    pub job_id: &'a str,
    pub opts: &'a CompiledOptions,
}

pub struct StepRef<'a> {
    pub key: &'a str,
    pub label: &'a str,
    pub line: usize,
}

pub fn check_dynamic_only(
    ctx: &DynamicCtx<'_>,
    info: StepRef<'_>,
    step: &Mapping,
    raw_uses: &str,
    diag: &mut AnalysisDiagnostics,
    used: &mut BTreeSet<String>,
) {
    let raw = step.get("timeout-minutes");
    let minutes = raw.and_then(timeout_minutes);
    if raw.is_some_and(|value| minutes.is_none() && !is_expression(value)) {
        diag.findings.push(finding(ctx.rel, info.line, format!(
            "{}: job \"{}\" step \"{}\" timeout-minutes must be a positive literal number (expressions need a reasoned allow entry)", ctx.rel, ctx.job_id, info.label
        ), Some(info.key)));
        return;
    }
    let global_cap = ctx.opts.max_minutes.min(GITHUB_MAX_MINUTES);
    if let Some(entry) = ctx.opts.allow.get(info.key) {
        if entry.reason.trim().is_empty() {
            diag.findings.push(finding(
                ctx.rel,
                info.line,
                format!("{}: allow entry `{}` needs a reason", ctx.rel, info.key),
                Some(info.key),
            ));
        }
        let cap = entry
            .max_minutes
            .map(|max| max.min(GITHUB_MAX_MINUTES))
            .unwrap_or(global_cap);
        if minutes.is_none_or(|value| {
            if value > global_cap {
                cap != global_cap
            } else {
                value > cap
                    || ctx
                        .opts
                        .min_action_cap
                        .is_none_or(|min| value > min || cap < min.min(global_cap))
            }
        }) {
            used.insert(info.key.to_string());
        }
        if let Some(minutes) = minutes {
            if minutes > cap {
                diag.findings.push(finding(
                    ctx.rel,
                    info.line,
                    format!(
                        "{}: job \"{}\" step \"{}\" timeout-minutes is {minutes}, over the {cap}-minute cap",
                        ctx.rel, ctx.job_id, info.label
                    ),
                    Some(info.key),
                ));
            }
        }
        return;
    }
    if let Some(minutes) = minutes {
        if minutes > global_cap {
            diag.findings.push(finding(
                ctx.rel,
                info.line,
                format!(
                    "{}: job \"{}\" step \"{}\" timeout-minutes is {minutes}, over the {global_cap}-minute cap",
                    ctx.rel, ctx.job_id, info.label
                ),
                Some(info.key),
            ));
            return;
        }
        if ctx
            .opts
            .min_action_cap
            .is_some_and(|min_cap| minutes <= min_cap)
        {
            return;
        }
    }
    emit_dynamic_uses(ctx, info, raw_uses, diag);
}

#[cfg(test)]
#[path = "dynamic_tests.rs"]
mod tests;

pub fn emit_dynamic_uses(
    ctx: &DynamicCtx<'_>,
    info: StepRef<'_>,
    raw_uses: &str,
    diag: &mut AnalysisDiagnostics,
) {
    diag.unanalyzable(
        ctx.opts.unanalyzable,
        finding(
            ctx.rel,
            info.line,
            format!(
                "{}: job \"{}\" step \"{}\" uses dynamic action `{raw_uses}`, which cannot be statically matched against configured actionCaps; use a concrete action reference or set timeout-minutes within the strictest action cap",
                ctx.rel, ctx.job_id, info.label
            ),
            Some(info.key),
        ),
    );
}

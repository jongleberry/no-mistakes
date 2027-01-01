use super::super::{
    allow,
    traces::{build_finding, Pending, Reach, SiteFinding},
    EffectCheck, ResolvedCallSite, RULE_ID,
};
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_core::config::v2::Unanalyzable;
use no_mistakes_rule_kernel::finding::{FindingCause, RuleFinding};
use std::collections::BTreeSet;
use std::path::PathBuf;

pub(super) fn emit_repeating(
    ctx: &EffectCheck<'_>,
    site: &ResolvedCallSite,
    kind: &str,
    message: &str,
    reach: &Reach,
    reported_offsets: &mut BTreeSet<(PathBuf, u32)>,
    findings: &mut Vec<Pending>,
) {
    let file = relative_slash_path(ctx.root, &site.file);
    if ctx.audit.usage.suppress(
        ctx.options
            .allow
            .iter()
            .map(|entry| allow::matches(entry, &file, site, site.line)),
    ) {
        return;
    }
    reported_offsets.insert((site.file.to_path_buf(), site.offset));
    findings.push(build_finding(
        SiteFinding {
            file,
            line: site.line,
            offset: site.offset,
            construct: "recursive call",
            callee: &site.source_callee,
            kind,
            caller: site.caller.as_deref(),
            base_message: message,
        },
        reach,
    ));
}

pub(super) fn emit_unanalyzable(
    ctx: &EffectCheck<'_>,
    site: &ResolvedCallSite,
    detail: &str,
    findings: &mut Vec<Pending>,
) {
    emit_uncertain(ctx, site, format!(
            "recursive call is unanalyzable: `{}` reaches a configured effect sink, and {detail}; pass a literal guard value, replace recursion with a set-based query, or add an `allow` entry",
            site.source_callee
        ), detail, findings);
}

pub(super) fn emit_uncertain(
    ctx: &EffectCheck<'_>,
    site: &ResolvedCallSite,
    message: String,
    detail: &str,
    findings: &mut Vec<Pending>,
) {
    let file = relative_slash_path(ctx.root, &site.file);
    // An allow entry counts as used under every policy, `ignore` included.
    if ctx.audit.usage.suppress(
        ctx.options
            .allow
            .iter()
            .map(|entry| allow::matches(entry, &file, site, site.line)),
    ) || ctx.unanalyzable == Unanalyzable::Ignore
    {
        return;
    }
    let causes = (ctx.unanalyzable == Unanalyzable::Advise)
        .then(|| FindingCause {
            kind: "unresolved-dispatch",
            file: file.clone(),
            line: Some(site.line as usize),
            callee: Some(site.source_callee.to_string()),
            detail: detail.to_owned(),
        })
        .into_iter()
        .collect();
    let msg = no_mistakes_rule_kernel::config::rules::entry_message::with_message(
        ctx.application.message.as_deref(),
        message,
    );
    findings.push(Pending::new(
        site.offset,
        RuleFinding {
            rule: RULE_ID.to_string(),
            file,
            line: site.line as usize,
            message: msg,
            import: Some(site.source_callee.to_string()),
            target: None,
            causes,
            uncovered_lines: Vec::new(),
        },
    ));
}

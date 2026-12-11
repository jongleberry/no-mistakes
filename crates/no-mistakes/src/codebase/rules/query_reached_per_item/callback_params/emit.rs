use super::super::allow as allow_rules;
use super::super::config::{Allowance, Options};
use super::super::traces::{build_finding, prefer_nontransaction, shortest, Reach, SiteFinding};
use super::super::NodeId;
use super::{ArgOutcome, CallbackArgCandidate};
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::rules::allow_audit::AllowAudit;
use crate::codebase::ts_source::relative_slash_path;
use no_mistakes_rule_kernel::finding::{FindingCause, RuleFinding};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(in super::super) struct EmitContext<'a> {
    pub root: &'a Path,
    pub options: &'a Options,
    pub audit: &'a AllowAudit,
    pub kind: &'a str,
    pub message: &'a str,
    pub excluded: &'a [NodeId],
    pub reachable: &'a BTreeMap<NodeId, Option<Reach>>,
    pub reported_offsets: &'a BTreeSet<(PathBuf, u32)>,
    pub session: Option<&'a AnalysisSession>,
}

pub(in super::super) fn emit_findings(
    ctx: &EmitContext<'_>,
    arg_candidates: Vec<CallbackArgCandidate<'_>>,
    findings: &mut Vec<(u32, RuleFinding)>,
) {
    for candidate in arg_candidates {
        if ctx
            .reported_offsets
            .contains(&(candidate.site.file.clone(), candidate.site.offset))
        {
            continue;
        }
        let unresolved = candidate.known.unresolved || candidate.incomplete.unresolved;
        if let Some(session) = ctx
            .session
            .filter(|_| ctx.effect(candidate.incomplete).is_some())
        {
            session.record_check_file_analysis_gap(super::super::RULE_ID, &candidate.site.file);
        }
        let reach = ctx.effect(candidate.known);
        if reach.is_none() && !unresolved {
            continue;
        }
        let file = relative_slash_path(ctx.root, &candidate.site.file);
        if ctx
            .audit
            .usage
            .suppress(ctx.options.allow.iter().map(|entry: &Allowance| {
                allow_rules::matches(entry, &file, candidate.site, candidate.site.line)
            }))
        {
            continue;
        }
        let Some(mut reach) = reach else {
            findings.push(unresolved_finding(candidate.site, file));
            continue;
        };
        reach.path.insert(0, candidate.site.source_callee.clone());
        findings.push(build_finding(
            SiteFinding {
                file,
                line: candidate.site.line,
                offset: candidate.site.offset,
                construct: "per-item callback argument",
                callee: &candidate.site.source_callee,
                kind: ctx.kind,
                caller: candidate.site.caller.as_deref(),
                base_message: ctx.message,
            },
            &reach,
        ));
    }
}

fn unresolved_finding(
    site: &crate::codebase::dependencies::graph::ResolvedCallSite,
    file: String,
) -> (u32, RuleFinding) {
    let line = site.line as usize;
    let callee = &site.source_callee;
    (
        site.offset,
        RuleFinding {
            rule: super::super::RULE_ID.to_string(),
            causes: vec![FindingCause {
                kind: "unresolved-dispatch",
                file: file.clone(),
                line: Some(line),
                callee: Some(callee.clone()),
                detail: "a possible callback target could not be resolved".to_string(),
            }],
            uncovered_lines: Vec::new(),
            file,
            line,
            message: format!("per-item callback argument to `{callee}` has an unresolved target"),
            import: Some(callee.clone()),
            target: None,
        },
    )
}

impl EmitContext<'_> {
    fn effect(&self, args: ArgOutcome) -> Option<Reach> {
        let direct = args.direct_sink.map(|(name, transaction)| Reach {
            path: vec![name],
            transaction,
        });
        let transitive = shortest(
            args.arg_nodes
                .iter()
                .filter(|node| self.excluded.binary_search(node).is_err())
                .filter_map(|node| self.reachable.get(node).cloned().flatten()),
        );
        direct
            .into_iter()
            .chain(transitive)
            .reduce(prefer_nontransaction)
    }
}

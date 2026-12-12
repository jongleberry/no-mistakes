use super::super::allow as allow_rules;
use super::super::config::{Allowance, Options};
use super::super::traces::{build_finding, prefer_nontransaction, shortest, Reach, SiteFinding};
use super::super::NodeId;
use super::{ArgOutcome, CallbackArgCandidate};
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::rules::allow_audit::AllowAudit;
use crate::codebase::ts_source::relative_slash_path;
use no_mistakes_rule_kernel::finding::{FindingCause, RuleFinding};
use no_mistakes_rule_kernel::suppression::{
    suppress_domain_findings_with_source_locations, SuppressedFinding, SuppressionTarget,
};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(in super::super) struct EmitContext<'a> {
    pub sources: Option<&'a crate::codebase::ts_source::SourceStore>,
    pub index: &'a super::PerItemParamIndex,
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
    suppressed: &mut Vec<SuppressedFinding>,
    findings: &mut Vec<(u32, RuleFinding)>,
) {
    let mut downstream = Vec::new();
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
        for (origin, mut path) in candidate.routes {
            let site = candidate.site;
            path.insert(0, site.source_callee.clone());
            let mut location = None;
            if let Some(id) = origin {
                let invocation = &ctx.index.direct_params[id];
                let source = relative_slash_path(ctx.root, &invocation.file);
                path.push(format!(
                    "{} ({}:{})",
                    invocation.callee, source, invocation.line
                ));
                // Leave caller directives in place. Otherwise submit the finding
                // at its suppressed invocation so the shared audit sees its use.
                if ctx.disabled(&invocation.file, invocation.line)
                    && !ctx.disabled(&site.file, site.line)
                {
                    location = Some((source, invocation.line as usize));
                }
            }
            let item = if let Some(mut reach) = reach.clone() {
                path.append(&mut reach.path);
                reach.path = path;
                build_finding(
                    SiteFinding {
                        file: file.clone(),
                        line: site.line,
                        offset: site.offset,
                        construct: "per-item callback argument",
                        callee: &site.source_callee,
                        kind: ctx.kind,
                        caller: site.caller.as_deref(),
                        base_message: ctx.message,
                    },
                    &reach,
                )
            } else {
                let mut finding = unresolved_finding(site, file.clone(), site.line as usize);
                if origin.is_some() {
                    finding
                        .message
                        .push_str(&format!(" via {}", path.join(" → ")));
                }
                (site.offset, finding)
            };
            if let Some(source) = location {
                downstream.push((item, source));
            } else {
                findings.push(item);
            }
        }
    }
    if let Some(sources) = ctx.sources {
        downstream.sort();
        downstream.dedup();
        suppressed.extend(suppress_domain_findings_with_source_locations(
            ctx.root,
            &mut downstream,
            sources,
            |((_, finding), _)| SuppressionTarget {
                domain: if finding.causes.is_empty() {
                    "rules"
                } else {
                    "advisories"
                },
                rule: &finding.rule,
                file: &finding.file,
                line: Some(finding.line),
                reason: &finding.message,
                identity: None,
            },
            |(_, (file, line))| Some((file.as_str(), Some(*line))),
        ));
        findings.extend(downstream.into_iter().map(|(item, _)| item));
    }
}

fn unresolved_finding(
    site: &crate::codebase::dependencies::graph::ResolvedCallSite,
    file: String,
    line: usize,
) -> RuleFinding {
    let callee = &site.source_callee;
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
    }
}

impl EmitContext<'_> {
    fn disabled(&self, file: &Path, line: u32) -> bool {
        self.sources
            .and_then(|sources| sources.suppressions_for_path(file))
            .is_some_and(|index| {
                index
                    .matching(super::super::RULE_ID, Some(line), true)
                    .is_some()
            })
    }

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

use super::super::allow as allow_rules;
use super::super::config::{Allowance, Options};
use super::super::traces::{build_finding, prefer_nontransaction, shortest, Reach, SiteFinding};
use super::super::NodeId;
use super::CallbackArgCandidate;
use crate::codebase::rules::allow_audit::AllowAudit;
use crate::codebase::ts_source::relative_slash_path;
use no_mistakes_rule_kernel::finding::RuleFinding;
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
        let direct = candidate.direct_sink.map(|(name, transaction)| Reach {
            path: vec![name],
            transaction,
        });
        let transitive = shortest(
            candidate
                .arg_nodes
                .iter()
                .filter(|node| ctx.excluded.binary_search(node).is_err())
                .filter_map(|node| ctx.reachable.get(node).cloned().flatten()),
        );
        let Some(mut reach) = direct
            .into_iter()
            .chain(transitive)
            .reduce(prefer_nontransaction)
        else {
            continue;
        };
        let file = relative_slash_path(ctx.root, &candidate.site.file);
        if ctx.audit.usage.suppress(
            ctx.options
                .allow
                .iter()
                .map(|entry: &Allowance| {
                    allow_rules::matches(entry, &file, candidate.site, candidate.site.line)
                }),
        ) {
            continue;
        }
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

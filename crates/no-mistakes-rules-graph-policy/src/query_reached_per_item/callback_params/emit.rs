use super::super::config::{Allowance, Options};
use super::super::traces::{
    build_finding, prefer_nontransaction, select_transitive_reach, Pending, Reach, SiteFinding,
};
use super::super::NodeId;
use super::{ArgOutcome, CallbackArgCandidate};
use crate::call_site_allow as allow_rules;
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::rules::allow_audit::AllowAudit;
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_rule_kernel::finding::{FindingCause, RuleFinding};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(in super::super) struct EmitContext<'a> {
    pub sources: Option<&'a no_mistakes_core::codebase::ts_source::SourceStore>,
    pub index: &'a super::PerItemParamIndex,
    pub root: &'a Path,
    pub options: &'a Options,
    pub audit: &'a AllowAudit,
    pub kind: &'a str,
    pub message: &'a str,
    pub rule_message: Option<&'a str>,
    pub excluded: &'a [NodeId],
    pub reachable: &'a BTreeMap<NodeId, Option<Reach>>,
    pub reported_offsets: &'a BTreeSet<(PathBuf, u32)>,
    pub session: Option<&'a AnalysisSession>,
    pub table_calls: &'a super::TableCalls<'a>,
}

pub(in super::super) fn emit_findings(
    ctx: &EmitContext<'_>,
    arg_candidates: Vec<CallbackArgCandidate<'_>>,
    findings: &mut Vec<Pending>,
) {
    for candidate in arg_candidates {
        if ctx
            .reported_offsets
            .contains(&(candidate.site.file.to_path_buf(), candidate.site.offset))
        {
            continue;
        }
        let unresolved = candidate.known.unresolved || candidate.incomplete.unresolved;
        if let Some(session) = ctx.session.filter(|_| {
            ctx.effect(&candidate.site.file, candidate.incomplete)
                .is_some()
        }) {
            session.record_check_file_analysis_gap(super::super::RULE_ID, &candidate.site.file);
        }
        let reach = ctx.effect(&candidate.site.file, candidate.known);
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
        for (route, mut path) in candidate.routes {
            let site = candidate.site;
            path.insert(0, site.source_callee.to_string());
            let mut location = None;
            if let Some(id) = route.origin {
                let (file, line, _, callee) = ctx.invocation(id);
                let source = relative_slash_path(ctx.root, file);
                path.push(format!("{callee} ({source}:{line})"));
                // The inner directive cannot justify an outer loop over the helper.
                if !candidate.uncertain
                    && !candidate.repeated
                    && !route.repeated
                    && ctx.disabled(file, line)
                    && !ctx.disabled(&site.file, site.line)
                {
                    location = Some((source, line as usize));
                }
            }
            let mut item = if let Some(mut reach) = reach
                .clone()
                .filter(|_| !candidate.uncertain || route.repeated)
            {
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
                let mut finding =
                    unresolved_finding(site, file.clone(), candidate.uncertain && !route.repeated);
                if route.origin.is_some() {
                    finding
                        .message
                        .push_str(&format!(" via {}", path.join(" → ")));
                }
                finding.message =
                    no_mistakes_rule_kernel::config::rules::entry_message::with_message(
                        ctx.rule_message,
                        finding.message,
                    );
                Pending::new(site.offset, finding)
            };
            item.invocation = route.origin.map(|id| ctx.invocation(id).2);
            item.downstream = location;
            findings.push(item);
        }
    }
}

fn unresolved_finding(
    site: &no_mistakes_core::codebase::dependencies::graph::ResolvedCallSite,
    file: String,
    uncertain_default: bool,
) -> RuleFinding {
    let line = site.line as usize;
    let callee = &site.source_callee;
    let (detail, message) = if uncertain_default {
        (
            "bound arguments may omit the value or supply undefined",
            format!("per-item callback argument to `{callee}` may run in a default initializer"),
        )
    } else {
        (
            "a possible callback target could not be resolved",
            format!("per-item callback argument to `{callee}` has an unresolved target"),
        )
    };
    RuleFinding {
        rule: super::super::RULE_ID.to_string(),
        causes: vec![FindingCause {
            kind: "unresolved-dispatch",
            file: file.clone(),
            line: Some(line),
            callee: Some(callee.to_string()),
            detail: detail.to_string(),
        }],
        uncovered_lines: Vec::new(),
        file,
        line,
        message,
        import: Some(callee.to_string()),
        target: None,
    }
}

impl EmitContext<'_> {
    /// File, line, offset and callee of a call that runs a parameter. The table
    /// calls follow the direct ones.
    fn invocation(&self, id: usize) -> (&Path, u32, u32, &str) {
        let direct = &self.index.direct_params;
        match direct.get(id) {
            Some(site) => (&site.file, site.line, site.offset, &site.callee),
            None => {
                let (file, table) = self.table_calls[id - direct.len()];
                (file, table.call.line, table.call.offset, &table.call.callee)
            }
        }
    }

    fn disabled(&self, file: &Path, line: u32) -> bool {
        self.sources
            .and_then(|sources| sources.suppressions_for_path(file))
            .is_some_and(|index| {
                index
                    .matching(super::super::RULE_ID, Some(line), true)
                    .is_some()
            })
    }

    fn effect(&self, site_file: &Path, args: ArgOutcome) -> Option<Reach> {
        let direct = args.direct_sink.map(|(name, transaction)| Reach {
            path: vec![name],
            cross_file_hops: 0,
            transaction,
        });
        let transitive = select_transitive_reach(
            site_file,
            args.arg_nodes.iter(),
            self.excluded,
            self.reachable,
        );
        direct
            .into_iter()
            .chain(transitive)
            .reduce(prefer_nontransaction)
    }
}

//! A computed call may run any member of its table, so each member is judged. A
//! table that cannot be read follows the `unanalyzable` policy.
use super::callback_params::{CallbackSinks, PerItemParamIndex, Table};
use super::traces::{build_finding, select_transitive_reach, Pending, Reach, SiteFinding};
use super::{exempt, relative_slash_path, CheckFactMap, DepGraph, NodeId, Options, RuleFinding};
use super::{TsFactLookup, RULE_ID};
use crate::codebase::dependencies::extract::DynamicDispatch;
use crate::codebase::rules::path_filter::RulePathFilter;
use crate::config::v2::schema::EffectKindConfig;
use crate::config::v2::Unanalyzable;
use no_mistakes_rule_kernel::finding::FindingCause;
use std::collections::BTreeMap;
use std::path::Path;

struct Dispatch<'a> {
    file: &'a Path,
    call: &'a DynamicDispatch,
    table: Option<Table<'a>>,
    reported: bool,
    unjudged: bool,
}

pub(super) struct Dispatches<'a>(Vec<Dispatch<'a>>);

/// What each readable table can reach for one effect.
pub(super) struct Judged(Vec<(usize, super::callback_params::ArgOutcome)>);

impl Judged {
    pub(super) fn roots(&self) -> impl Iterator<Item = &NodeId> {
        self.0.iter().flat_map(|(_, targets)| targets.arg_nodes.iter())
    }
}

pub(super) struct Effect<'a> {
    pub root: &'a Path,
    pub kind: &'a str,
    pub message: &'a str,
    pub excluded: &'a [NodeId],
    pub reachable: &'a BTreeMap<NodeId, Option<Reach>>,
}

impl<'a> Dispatches<'a> {
    pub(super) fn select(
        graph: &DepGraph,
        facts: &'a CheckFactMap,
        filter: &RulePathFilter,
        options: &Options,
        index: &PerItemParamIndex,
    ) -> Self {
        let mut found = Vec::new();
        for file in facts.graph_file_universe() {
            let Some(ts) = facts.get_ts_facts(file) else {
                continue;
            };
            if ts.parse_error.is_some() || ts.operational_error.is_some() || !filter.is_match(file) {
                continue;
            }
            for call in &ts.dispatch.calls {
                if options.exempt_capped_cursor_page_reads && call.capped_cursor_page_read {
                    continue;
                }
                found.push(Dispatch {
                    file,
                    call,
                    table: index.dispatch_table(graph, facts, file, call),
                    reported: false,
                    unjudged: false,
                });
            }
        }
        Self(found)
    }

    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(super) fn judge(
        &self,
        graph: &DepGraph,
        facts: &CheckFactMap,
        index: &PerItemParamIndex,
        sinks: CallbackSinks<'_>,
        effect: &EffectKindConfig,
        excluded: &[NodeId],
    ) -> Judged {
        let judged = self.0.iter().enumerate().filter_map(|(at, dispatch)| {
            let caller = dispatch.call.caller.as_deref();
            if caller.is_some_and(|caller| exempt(effect, caller)) {
                return None;
            }
            let table = dispatch.table.as_ref()?;
            let targets = index.judge_table(graph, facts, table, sinks, effect, excluded);
            Some((at, targets))
        });
        Judged(judged.collect())
    }

    pub(super) fn emit(&mut self, ctx: &Effect<'_>, judged: Judged, findings: &mut Vec<Pending>) {
        for (at, targets) in judged.0 {
            let dispatch = &mut self.0[at];
            let direct = targets.direct_sink.map(|(name, transaction)| Reach {
                path: vec![name],
                cross_file_hops: 0,
                transaction,
            });
            let reach = direct.or_else(|| {
                let nodes = targets.arg_nodes.iter();
                select_transitive_reach(dispatch.file, nodes, ctx.excluded, ctx.reachable)
            });
            let Some(reach) = reach else {
                dispatch.unjudged |= targets.unresolved;
                continue;
            };
            dispatch.reported = true;
            findings.push(build_finding(
                SiteFinding {
                    file: relative_slash_path(ctx.root, dispatch.file),
                    line: dispatch.call.line,
                    offset: dispatch.call.offset,
                    construct: &dispatch.call.construct,
                    callee: &dispatch.call.callee,
                    kind: ctx.kind,
                    caller: dispatch.call.caller.as_deref(),
                    base_message: ctx.message,
                },
                &reach,
            ));
        }
    }

    /// The calls that no member proves and no member clears.
    pub(super) fn unreadable(self, root: &Path, policy: Unanalyzable) -> Vec<Pending> {
        if policy == Unanalyzable::Ignore {
            return Vec::new();
        }
        self.0
            .into_iter()
            .filter(|dispatch| !dispatch.reported)
            .filter(|dispatch| dispatch.table.is_none() || dispatch.unjudged)
            .map(|dispatch| unjudged_finding(root, policy, dispatch.file, dispatch.call))
            .collect()
    }
}

fn unjudged_finding(
    root: &Path,
    policy: Unanalyzable,
    path: &Path,
    call: &DynamicDispatch,
) -> Pending {
    let file = relative_slash_path(root, path);
    let line = call.line as usize;
    // Causes mark an advisory; a `report` finding carries none.
    let causes = match policy {
        Unanalyzable::Advise => vec![FindingCause {
            kind: "unresolved-dispatch",
            file: file.clone(),
            line: Some(line),
            callee: Some(call.callee.clone()),
            detail: "the called function is chosen at runtime".to_string(),
        }],
        _ => Vec::new(),
    };
    let finding = RuleFinding {
        rule: RULE_ID.to_string(),
        file,
        line,
        message: format!(
            "cannot verify {RULE_ID}: the {} call `{}` chooses its function at runtime from a table that cannot be read in full, so it may reach a configured effect sink; declare the table as a `const` object literal that lists every function and is not changed, call the functions by name, or add a justified suppression",
            call.construct, call.callee
        ),
        import: Some(call.callee.clone()),
        target: Some("unanalyzable".to_string()),
        causes,
        uncovered_lines: Vec::new(),
    };
    Pending::new(call.offset, finding)
}

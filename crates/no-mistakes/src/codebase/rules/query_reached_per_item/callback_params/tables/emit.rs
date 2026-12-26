use super::super::super::traces::{select_transitive_reach, Pending, Reach};
use super::super::super::RULE_ID;
use super::super::EmitContext;
use super::TableCandidate;
use crate::codebase::rules::call_site_allow::matches_call;
use crate::codebase::ts_source::relative_slash_path;
use no_mistakes_rule_kernel::file_diagnostics::Unanalyzable;
use no_mistakes_rule_kernel::finding::{FindingCause, RuleFinding};

const FIX: &str =
    "call the function by name, batch the call before the loop, or add an `allow` entry";

pub(in super::super::super) fn emit_table_calls(
    ctx: &EmitContext<'_>,
    candidates: Vec<TableCandidate<'_>>,
    unanalyzable: Unanalyzable,
    findings: &mut Vec<Pending>,
) {
    for candidate in candidates {
        let call = &candidate.table.call;
        if ctx
            .reported_offsets
            .contains(&(candidate.file.to_path_buf(), call.offset))
        {
            continue;
        }
        let Some(reason) = reason(ctx, &candidate) else {
            continue;
        };
        let file = relative_slash_path(ctx.root, candidate.file);
        let caller = candidate.table.caller.as_deref();
        // An entry counts as used under every policy, `ignore` included.
        if ctx.audit.usage.suppress(
            ctx.options
                .allow
                .iter()
                .map(|entry| matches_call(entry, &file, &call.callee, caller, call.line)),
        ) || unanalyzable == Unanalyzable::Ignore
        {
            continue;
        }
        let causes = (unanalyzable == Unanalyzable::Advise)
            .then(|| FindingCause {
                kind: "unresolved-dispatch",
                file: file.clone(),
                line: Some(call.line as usize),
                callee: Some(call.callee.clone()),
                detail: "a key picks the called function at run time".to_string(),
            })
            .into_iter()
            .collect();
        findings.push(Pending::new(
            call.offset,
            RuleFinding {
                rule: RULE_ID.to_string(),
                file,
                line: call.line as usize,
                message: no_mistakes_rule_kernel::config::rules::entry_message::with_message(
                    ctx.rule_message,
                    format!(
                        "per-item call is unanalyzable: {} `{}` picks its function at run time, and {reason}; {FIX}",
                        call.construct, call.callee
                    ),
                ),
                import: Some(call.callee.clone()),
                target: None,
                causes,
                uncovered_lines: Vec::new(),
            },
        ));
    }
}

fn reason(ctx: &EmitContext<'_>, candidate: &TableCandidate<'_>) -> Option<String> {
    let choices = &candidate.choices;
    let direct = choices.sink.as_ref().map(|name| Reach {
        path: vec![name.clone()],
        cross_file_hops: 0,
        transaction: false,
    });
    let reach = direct.or_else(|| {
        select_transitive_reach(
            candidate.file,
            choices.nodes.iter(),
            ctx.excluded,
            ctx.reachable,
        )
    });
    match reach {
        Some(reach) => Some(format!(
            "one of its choices reaches `{}` via {}",
            ctx.kind,
            reach.path.join(" → ")
        )),
        None => choices
            .unread
            .then(|| "not all of its choices can be read".to_string()),
    }
}

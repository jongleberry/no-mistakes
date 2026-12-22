use super::emit::{emit_walk_output, parse_yaml, EmitCtx};
use super::options::Allow;
use super::scan::LocalAction;
use super::visit::{visit, IfScope, WalkOutput};
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, Unanalyzable};
use serde_yaml::Value;
use std::collections::BTreeSet;

const MAX_COMPOSITE_DEPTH: usize = 8;

pub(super) struct CompositeCtx<'a> {
    pub(super) caller: &'a str,
    pub(super) target: &'a str,
    pub(super) allow: Allow<'a>,
    pub(super) exemptions: &'a BTreeSet<String>,
    pub(super) policy: Unanalyzable,
    pub(super) load_action: &'a dyn Fn(&str) -> LocalAction,
}

pub(super) struct CallSite<'a> {
    pub(super) file: &'a str,
    pub(super) line: usize,
    pub(super) uses: &'a str,
}

pub(super) fn check_local_action(
    ctx: &CompositeCtx<'_>,
    call: CallSite<'_>,
    visited: &mut BTreeSet<String>,
    depth: usize,
    diagnostics: &mut AnalysisDiagnostics,
) {
    if depth >= MAX_COMPOSITE_DEPTH {
        diagnostics.unanalyzable(
            ctx.policy,
            super::findings::unresolved(
                call.file,
                call.line,
                ctx.target,
                "local composite action nesting exceeds maximum depth",
            ),
        );
        return;
    }
    let (action_rel, source) = match (ctx.load_action)(call.uses) {
        LocalAction::Found { rel, source } => (rel, source),
        LocalAction::Unreadable { rel, error } => {
            diagnostics.unanalyzable(
                ctx.policy,
                super::findings::unresolved(
                    &rel,
                    1,
                    ctx.target,
                    &format!("cannot read local action ({error})"),
                ),
            );
            return;
        }
        LocalAction::Unresolved { error } => {
            diagnostics.unanalyzable(
                ctx.policy,
                super::findings::unresolved(call.file, call.line, ctx.target, &error),
            );
            return;
        }
        LocalAction::Missing => return,
    };
    if !visited.insert(action_rel.clone()) {
        return;
    }
    let Some((value, document)) = parse_yaml(&action_rel, &source, ctx.policy, diagnostics) else {
        return;
    };
    if !value
        .get("runs")
        .and_then(|runs| runs.get("using"))
        .and_then(Value::as_str)
        .is_some_and(|using| using.eq_ignore_ascii_case("composite"))
    {
        return;
    }
    let mut out = WalkOutput::default();
    let root_id = document.roots().first().copied();
    visit(&value, root_id, &document, false, IfScope::Action, &mut out);
    emit_walk_output(
        &EmitCtx {
            rel: &action_rel,
            target: ctx.target,
            caller: Some(ctx.caller),
            allow: ctx.allow,
            exemptions: ctx.exemptions,
            policy: ctx.policy,
        },
        &out,
        diagnostics,
    );
    for (nested_uses, line) in out.step_uses {
        check_local_action(
            ctx,
            CallSite {
                file: &action_rel,
                line,
                uses: &nested_uses,
            },
            visited,
            depth + 1,
            diagnostics,
        );
    }
}

//! An opaque row receiving plain props needs evidence that the same state
//! and a matching pending action actually cross the component boundary.
use super::super::match_pair::{keys::release_line, ResolvedState};
use super::{
    env, resolve_handler_source, resolve_state, ChildCtx, ChildUse, IssueKind, ResolvedProp,
    RowGuard, UnitFacts, ValueSource,
};
use crate::shared_pending_id::facts::RowKey;
use std::path::Path;

fn passes_pending_action(ctx: &ChildCtx<'_, '_>, child: &ChildUse) -> bool {
    let env = env::build_env(ctx.caller_path, ctx.caller_unit, ctx.caller_env, child);
    env.iter().any(|(_, value)| {
        let (ResolvedProp::Source {
            owner_file,
            owner_unit,
            source,
        }
        | ResolvedProp::EqRow {
            owner_file,
            owner_unit,
            source,
            ..
        }) = value
        else {
            return false;
        };
        let Some(st) = resolve_state(ctx.link, owner_file, owner_unit, source) else {
            return false;
        };
        env.iter().any(|(_, prop)| {
            let (ResolvedProp::Source {
                owner_file,
                owner_unit,
                source,
            }
            | ResolvedProp::Action {
                owner_file,
                owner_unit,
                action: super::ActionCall::Ref { source, .. },
            }) = prop
            else {
                return false;
            };
            let Some(handler) = resolve_handler_source(ctx.link, owner_file, owner_unit, source)
            else {
                return false;
            };
            std::ptr::eq(handler.owner_unit, st.owner_unit)
                && handler.calls == st.calls
                && release_line(
                    ctx.link,
                    &handler.owner_file,
                    handler.handler,
                    st.state.id,
                    &[],
                )
                .is_some()
        })
    })
}

pub(super) fn guard_state<'a>(
    ctx: &ChildCtx<'a, '_>,
    guard: &RowGuard,
    file: &Path,
    unit: &'a UnitFacts,
    source: &ValueSource,
    key: &RowKey,
    unknown: &mut Option<IssueKind>,
) -> Option<(ResolvedState<'a>, Vec<usize>)> {
    let Some(st) = super::resolve_state(ctx.link, file, unit, source) else {
        *unknown = super::super::unresolved_hook_name(ctx.link, file, unit, source)
            .map(|hook_name| IssueKind::UnanalyzableHook { hook_name });
        return None;
    };
    if super::super::match_pair::is_quiet_state(st.state) {
        return None;
    }
    let transitions = super::transition_locks(ctx, &st, guard)?;
    if matches!(key, RowKey::Unknown) {
        *unknown = Some(IssueKind::UnanalyzableKey);
        return None;
    }
    *unknown = Some(IssueKind::UnanalyzableAction);
    Some((st, transitions))
}

pub(super) fn report_unresolved_child(
    ctx: &super::ChildCtx<'_, '_>,
    child: &ChildUse,
    issues: &mut Vec<super::Issue>,
) {
    if (child.in_list || ctx.caller_in_list)
        && (passes_pending_action(ctx, child)
            || ctx.depth < super::MAX_CHILD_DEPTH
                && child.in_list
                && child.props.iter().any(|(_, v)| {
                    matches!(v, crate::shared_pending_id::facts::PropVal::EqRow { .. })
                }))
    {
        issues.push(super::Issue {
            file: ctx.caller_path.to_path_buf(),
            line: child.line,
            kind: IssueKind::UnanalyzableChild,
        });
    }
}

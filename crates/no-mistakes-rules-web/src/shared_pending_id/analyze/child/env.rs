//! Prop binding environment for recursive child component matching.

use super::super::match_pair::{resolve_state, transition_for_state, ResolvedState};
use crate::shared_pending_id::facts::{
    ActionCall, ChildUse, PropVal, RowGuard, RowKey, UnitFacts, ValueSource,
};
use std::path::{Path, PathBuf};

type PropEnv<'a> = [(String, ResolvedProp<'a>)];

pub(super) fn env_get<'a, 'b>(env: &'b PropEnv<'a>, name: &str) -> Option<&'b ResolvedProp<'a>> {
    env.iter().find(|(k, _)| k == name).map(|(_, v)| v)
}

#[derive(Clone)]
pub(super) enum ResolvedProp<'a> {
    Source {
        owner_file: PathBuf,
        owner_unit: &'a UnitFacts,
        source: ValueSource,
    },
    EqRow {
        owner_file: PathBuf,
        owner_unit: &'a UnitFacts,
        source: ValueSource,
        row_key: RowKey,
    },
    GlobalBusy {
        owner_file: PathBuf,
        owner_unit: &'a UnitFacts,
        source: ValueSource,
    },
    Action {
        owner_file: PathBuf,
        owner_unit: &'a UnitFacts,
        action: ActionCall,
    },
}

pub(super) fn build_env<'a>(
    caller_path: &Path,
    caller_unit: &'a UnitFacts,
    caller_env: &[(String, ResolvedProp<'a>)],
    child: &ChildUse,
) -> Vec<(String, ResolvedProp<'a>)> {
    let mut env = Vec::new();
    for (name, pval) in &child.props {
        let resolved = match pval {
            PropVal::Source(ValueSource::Prop(prop)) => env_get(caller_env, prop).cloned(),
            PropVal::Source(src) => resolve_prop_source(src, caller_path, caller_unit, caller_env)
                .map(|(f, u, s)| ResolvedProp::Source {
                    owner_file: f,
                    owner_unit: u,
                    source: s,
                }),
            PropVal::EqRow {
                source, row_key, ..
            } => resolve_prop_source(source, caller_path, caller_unit, caller_env).map(
                |(f, u, s)| ResolvedProp::EqRow {
                    owner_file: f,
                    owner_unit: u,
                    source: s,
                    row_key: row_key.clone(),
                },
            ),
            PropVal::GlobalBusy(src) => {
                resolve_prop_source(src, caller_path, caller_unit, caller_env).map(|(f, u, s)| {
                    ResolvedProp::GlobalBusy {
                        owner_file: f,
                        owner_unit: u,
                        source: s,
                    }
                })
            }
            PropVal::Action(action) => Some(ResolvedProp::Action {
                owner_file: caller_path.to_path_buf(),
                owner_unit: caller_unit,
                action: action.clone(),
            }),
            PropVal::Unknown => None,
        };
        if let Some(val) = resolved {
            env.push((name.clone(), val));
        }
    }
    env
}

pub(super) fn resolve_prop_source<'a>(
    source: &ValueSource,
    file: &Path,
    unit: &'a UnitFacts,
    env: &PropEnv<'a>,
) -> Option<(PathBuf, &'a UnitFacts, ValueSource)> {
    match source {
        ValueSource::Prop(prop) => match env_get(env, prop)? {
            ResolvedProp::Source {
                owner_file,
                owner_unit,
                source,
            }
            | ResolvedProp::Action {
                owner_file,
                owner_unit,
                action: ActionCall::Ref { source, .. },
            } => Some((owner_file.clone(), owner_unit, source.clone())),
            _ => None,
        },
        ValueSource::PropSlot { prop, slot } => {
            let ResolvedProp::Source {
                owner_file,
                owner_unit,
                source: ValueSource::WholeHook(call_id),
            } = env_get(env, prop)?
            else {
                return None;
            };
            let slot = slot.clone();
            Some((
                owner_file.clone(),
                owner_unit,
                ValueSource::HookSlot {
                    call_id: *call_id,
                    slot,
                },
            ))
        }
        other => Some((file.to_path_buf(), unit, other.clone())),
    }
}

// A scalar lock covers every handler. A transition covers only its own writes.
pub(super) fn transition_locks(
    ctx: &super::ChildCtx<'_, '_>,
    st: &ResolvedState<'_>,
    guard: &RowGuard,
) -> Option<Vec<usize>> {
    let mut transitions = Vec::new();
    for lock in &guard.global_locked_sources {
        let (file, unit, source) = match lock {
            ValueSource::Prop(prop) => match env_get(ctx.caller_env, prop) {
                Some(
                    ResolvedProp::Source {
                        owner_file,
                        owner_unit,
                        source,
                    }
                    | ResolvedProp::GlobalBusy {
                        owner_file,
                        owner_unit,
                        source,
                    },
                ) => (owner_file.as_path(), *owner_unit, source),
                _ => continue,
            },
            _ => (ctx.caller_path, ctx.caller_unit, lock),
        };
        if resolve_state(ctx.link, file, unit, source).is_some_and(|ls| ls.same_binding(st)) {
            return None;
        }
        if let Some(id) = transition_for_state(ctx.link, file, unit, source, st) {
            transitions.push(id);
        }
    }
    Some(transitions)
}

pub(super) fn report_unresolved_child(
    ctx: &super::ChildCtx<'_, '_>,
    child: &ChildUse,
    issues: &mut Vec<super::Issue>,
) {
    if child.in_list
        && (super::unresolved::passes_pending_action(ctx, child)
            || child
                .props
                .iter()
                .any(|(_, v)| matches!(v, PropVal::EqRow { .. })))
    {
        issues.push(super::Issue {
            file: ctx.caller_path.to_path_buf(),
            line: child.line,
            kind: super::IssueKind::UnanalyzableHook {
                hook_name: "child component".into(),
            },
        });
    }
}

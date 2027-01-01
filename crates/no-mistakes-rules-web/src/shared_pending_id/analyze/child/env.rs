//! Prop binding environment for recursive child component matching.

use super::super::match_pair::{collect_lock, ResolvedState};
use crate::shared_pending_id::facts::{
    ActionCall, ChildUse, PropVal, RowGuard, RowKey, UnitFacts, ValueSource,
};
use std::path::{Path, PathBuf};

type Locks<'a> = Vec<(PathBuf, &'a UnitFacts, ValueSource)>;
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
        locks: Locks<'a>,
    },
    GlobalBusy(Locks<'a>),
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
    let bind_locks = |sources: &[ValueSource]| {
        let mut locks = Vec::new();
        for src in sources {
            if let ValueSource::Prop(name) = src {
                if let Some(ResolvedProp::GlobalBusy(inner)) = env_get(caller_env, name) {
                    locks.extend(inner.iter().cloned());
                    continue;
                }
            }
            locks.extend(resolve_prop_source(
                src,
                caller_path,
                caller_unit,
                caller_env,
            ));
        }
        locks
    };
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
                source,
                row_key,
                locks,
                ..
            } => resolve_prop_source(source, caller_path, caller_unit, caller_env).map(
                |(f, u, s)| ResolvedProp::EqRow {
                    owner_file: f,
                    owner_unit: u,
                    source: s,
                    row_key: row_key.clone(),
                    locks: bind_locks(locks),
                },
            ),
            PropVal::GlobalBusy(sources) => {
                let locks = bind_locks(sources);
                Some(ResolvedProp::GlobalBusy(locks))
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
        if let ValueSource::Prop(name) = lock {
            if let Some(ResolvedProp::GlobalBusy(locks) | ResolvedProp::EqRow { locks, .. }) =
                env_get(ctx.caller_env, name)
            {
                for (file, unit, source) in locks {
                    if collect_lock(ctx.link, file, unit, source, st, &mut transitions) {
                        return None;
                    }
                }
                continue;
            }
        }
        if let Some((file, unit, source)) =
            resolve_prop_source(lock, ctx.caller_path, ctx.caller_unit, ctx.caller_env)
        {
            if collect_lock(ctx.link, &file, unit, &source, st, &mut transitions) {
                return None;
            }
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

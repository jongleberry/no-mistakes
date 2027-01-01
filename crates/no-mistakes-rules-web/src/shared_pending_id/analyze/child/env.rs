//! Prop binding environment for recursive child component matching.

use super::super::match_pair::{resolve_state, ResolvedState};
use crate::shared_pending_id::facts::{
    ActionCall, ChildUse, PropVal, RowGuard, RowKey, UnitFacts, ValueSource,
};
use crate::shared_pending_id::link::Link;
use std::path::{Path, PathBuf};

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
            PropVal::Source(src) => resolve_prop_source(src, caller_path, caller_unit, caller_env)
                .map(|(owner_file, owner_unit, source)| ResolvedProp::Source {
                    owner_file,
                    owner_unit,
                    source,
                }),
            PropVal::EqRow {
                source, row_key, ..
            } => resolve_prop_source(source, caller_path, caller_unit, caller_env).map(
                |(owner_file, owner_unit, source)| ResolvedProp::EqRow {
                    owner_file,
                    owner_unit,
                    source,
                    row_key: row_key.clone(),
                },
            ),
            PropVal::GlobalBusy(src) => {
                resolve_prop_source(src, caller_path, caller_unit, caller_env).map(
                    |(owner_file, owner_unit, source)| ResolvedProp::GlobalBusy {
                        owner_file,
                        owner_unit,
                        source,
                    },
                )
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
    env: &[(String, ResolvedProp<'a>)],
) -> Option<(PathBuf, &'a UnitFacts, ValueSource)> {
    match source {
        ValueSource::Prop(prop) => match env.iter().find(|(k, _)| k == prop).map(|(_, v)| v)? {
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
            } = env.iter().find(|(k, _)| k == prop).map(|(_, v)| v)?
            else {
                return None;
            };
            Some((
                owner_file.clone(),
                owner_unit,
                ValueSource::HookSlot {
                    call_id: *call_id,
                    slot: slot.clone(),
                },
            ))
        }
        other => Some((file.to_path_buf(), unit, other.clone())),
    }
}

pub(super) fn env_globally_locks(
    link: &Link<'_>,
    env: &[(String, ResolvedProp<'_>)],
    st: &ResolvedState<'_>,
    cguard: &RowGuard,
) -> bool {
    cguard.global_locked_sources.iter().any(|lock| match lock {
        ValueSource::TransitionPending(_) => true,
        ValueSource::Prop(prop) => match env.iter().find(|(k, _)| k == prop).map(|(_, v)| v) {
            Some(ResolvedProp::GlobalBusy {
                source: ValueSource::TransitionPending(_),
                ..
            })
            | Some(ResolvedProp::Source {
                source: ValueSource::TransitionPending(_),
                ..
            }) => true,
            Some(ResolvedProp::GlobalBusy {
                owner_file,
                owner_unit,
                source,
            }) => resolve_state(link, owner_file, owner_unit, source)
                .is_some_and(|ls| ls.owner_file == st.owner_file && ls.state.id == st.state.id),
            _ => false,
        },
        _ => false,
    })
}

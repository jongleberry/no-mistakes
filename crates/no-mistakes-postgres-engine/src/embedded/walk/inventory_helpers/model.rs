use crate::embedded::EmbeddedSqlCall;
use crate::fx::{FxHashMap, FxHashSet};
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ExecutorSlot {
    Positional(usize),
    OptionProperty(usize, String),
}

impl ExecutorSlot {
    pub fn arg_index(&self) -> usize {
        match self {
            Self::Positional(arg) | Self::OptionProperty(arg, _) => *arg,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ExecutorOrigin {
    Param(usize),
    ParamProp(usize, String),
    /// Name bound from parameter `usize` through an unmodeled pattern (nested
    /// destructuring, array pattern, rest, computed key, or default).
    ParamUnmodeled(usize),
}

impl ExecutorOrigin {
    pub fn param_index(&self) -> usize {
        match self {
            Self::Param(p) | Self::ParamProp(p, _) | Self::ParamUnmodeled(p) => *p,
        }
    }

    pub fn member(&self, prop: &str, callable_only: bool) -> Option<(Self, bool)> {
        match self {
            Self::Param(idx) if !callable_only => {
                Some((Self::ParamProp(*idx, prop.to_owned()), prop == "query"))
            }
            Self::ParamProp(_, _) if prop == "query" && !callable_only => {
                Some((self.clone(), true))
            }
            Self::ParamUnmodeled(idx) => Some((Self::ParamUnmodeled(*idx), false)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HelperCallee {
    LocalFn(u32),
    Name(String),
    Member(String, String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InventoryEffect {
    DirectSql {
        origin: ExecutorOrigin,
        call_span: (u32, u32),
        fallback_sql: Option<String>,
    },
    ForwardCall {
        origin: ExecutorOrigin,
        call_span: (u32, u32),
        callee: Option<HelperCallee>,
        target_slot: ExecutorSlot,
        /// True when an options-object parameter was forwarded whole, so an
        /// incoming `OptionProperty(_, prop)` keeps `prop` at `target_arg`.
        passthrough_options: bool,
    },
    Unresolved {
        origin: ExecutorOrigin,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EffectResolution<'a> {
    Unrelated,
    DirectSql {
        call_span: (u32, u32),
        fallback_sql: Option<&'a str>,
    },
    ForwardCall {
        callee: &'a HelperCallee,
        target_slot: ExecutorSlot,
    },
    Unresolved,
}

impl InventoryEffect {
    /// Single decision for how an effect interacts with a caller's executor
    /// slot. Any effect on the passed argument that is not proven matched to
    /// the slot resolves to `Unresolved` and is never silently dropped.
    pub fn resolve_for_slot(&self, slot: &ExecutorSlot, recorded: bool) -> EffectResolution<'_> {
        let origin = match self {
            Self::DirectSql { origin, .. }
            | Self::ForwardCall { origin, .. }
            | Self::Unresolved { origin } => origin,
        };
        if origin.param_index() != slot.arg_index() {
            return EffectResolution::Unrelated;
        }
        if let (ExecutorOrigin::ParamProp(_, prop), ExecutorSlot::OptionProperty(_, slot_prop)) =
            (origin, slot)
        {
            if prop != slot_prop {
                return EffectResolution::Unrelated;
            }
        }
        match self {
            Self::ForwardCall { call_span, .. } if recorded => EffectResolution::DirectSql {
                call_span: *call_span,
                fallback_sql: None,
            },
            Self::DirectSql {
                call_span,
                fallback_sql,
                ..
            } if origin_matches_slot(origin, slot) => EffectResolution::DirectSql {
                call_span: *call_span,
                fallback_sql: fallback_sql.as_deref(),
            },
            Self::ForwardCall {
                callee: Some(callee),
                target_slot: ExecutorSlot::Positional(target_idx),
                passthrough_options: true,
                ..
            } if matches!(origin, ExecutorOrigin::Param(_)) => {
                let next_slot = match slot {
                    ExecutorSlot::Positional(_) => ExecutorSlot::Positional(*target_idx),
                    ExecutorSlot::OptionProperty(_, slot_prop) => {
                        ExecutorSlot::OptionProperty(*target_idx, slot_prop.clone())
                    }
                };
                EffectResolution::ForwardCall {
                    callee,
                    target_slot: next_slot,
                }
            }
            Self::ForwardCall {
                callee: Some(callee),
                target_slot,
                ..
            } if origin_matches_slot(origin, slot) => EffectResolution::ForwardCall {
                callee,
                target_slot: target_slot.clone(),
            },
            _ => EffectResolution::Unresolved,
        }
    }
}

fn origin_matches_slot(origin: &ExecutorOrigin, slot: &ExecutorSlot) -> bool {
    match (origin, slot) {
        (ExecutorOrigin::Param(_), ExecutorSlot::Positional(_)) => true,
        (ExecutorOrigin::ParamProp(_, prop), ExecutorSlot::Positional(_)) => prop == "query",
        (ExecutorOrigin::ParamProp(_, prop), ExecutorSlot::OptionProperty(_, slot_prop)) => {
            prop == slot_prop
        }
        _ => false,
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InventoryHelper {
    pub effects: Vec<InventoryEffect>,
    pub rest_param: Option<usize>,
    pub rest_used: bool,
    pub alias: Option<HelperCallee>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InventoryHelpers {
    pub top_level: FxHashMap<String, InventoryHelper>,
    pub scoped: FxHashMap<u32, InventoryHelper>,
    pub covered_spans: FxHashSet<(u32, u32)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InventoryHelperInvocation {
    pub callee: Option<HelperCallee>,
    pub slot: Option<ExecutorSlot>,
    pub relative_owners: Vec<u32>,
    pub call: EmbeddedSqlCall,
    pub span: (u32, u32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InventoryHelperCall {
    pub call: EmbeddedSqlCall,
    /// Target file whose own `embedded.calls` already contains this SQL call.
    /// When that file is scanned by `postgres-lock-inventory`, the helper call
    /// site adds nothing so the lock or gap is listed only once.
    pub origin_file: Option<PathBuf>,
}

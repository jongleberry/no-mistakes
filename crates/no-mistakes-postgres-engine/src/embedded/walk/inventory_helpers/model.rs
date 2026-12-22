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
    /// destructuring, array pattern, rest, or computed key).
    ParamUnmodeled(usize, Option<String>),
    Rest(usize, Vec<String>),
}

impl ExecutorOrigin {
    pub fn param_index(&self) -> usize {
        match self {
            Self::Param(p)
            | Self::ParamProp(p, _)
            | Self::ParamUnmodeled(p, _)
            | Self::Rest(p, _) => *p,
        }
    }

    pub fn member(&self, prop: &str, callable_only: bool) -> Option<(Self, bool)> {
        match self {
            Self::Rest(_, keys) if keys.iter().any(|k| k == prop) => None,
            Self::Param(idx) | Self::Rest(idx, _) if !callable_only => {
                Some((Self::ParamProp(*idx, prop.to_owned()), prop == "query"))
            }
            Self::ParamProp(_, _) if prop == "query" && !callable_only => {
                Some((self.clone(), true))
            }
            Self::ParamUnmodeled(..) => Some((self.clone(), false)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HelperCallee {
    LocalFn(u32),
    Imported(String, String),
    Name(String),
    Member(String, String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InventoryEffect {
    DirectSql {
        origin: ExecutorOrigin,
        call_span: (u32, u32),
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
        call_span: (u32, u32),
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EffectResolution<'a> {
    Unrelated,
    DirectSql {
        call_span: (u32, u32),
    },
    ForwardCall {
        callee: &'a HelperCallee,
        target_slot: ExecutorSlot,
    },
    Unresolved,
}

impl InventoryEffect {
    pub fn resolve_for_slot(
        &self,
        slot: &ExecutorSlot,
        recorded: bool,
        queries: &super::InventoryHelpers,
    ) -> EffectResolution<'_> {
        let origin = match self {
            Self::DirectSql { origin, .. }
            | Self::ForwardCall { origin, .. }
            | Self::Unresolved { origin, .. } => origin,
        };
        if origin.param_index() != slot.arg_index() {
            return EffectResolution::Unrelated;
        }
        if let (ExecutorOrigin::Rest(_, excluded), ExecutorSlot::OptionProperty(_, key)) =
            (origin, slot)
        {
            if excluded.contains(key) {
                return EffectResolution::Unrelated;
            }
        }
        if let (
            ExecutorOrigin::ParamProp(_, prop) | ExecutorOrigin::ParamUnmodeled(_, Some(prop)),
            ExecutorSlot::OptionProperty(_, slot_prop),
        ) = (origin, slot)
        {
            if prop != slot_prop {
                return EffectResolution::Unrelated;
            }
        }
        match self {
            Self::DirectSql {
                origin: ExecutorOrigin::ParamProp(_, name),
                call_span,
            } if matches!(slot, ExecutorSlot::Positional(_)) && name != "query" => {
                // An opaque method receiving SQL is still an unknown sink.
                if queries
                    .queries
                    .get(call_span)
                    .and_then(|q| q.sql_text.as_deref())
                    .is_some_and(crate::embedded::has_diagnostic_leading_statement)
                {
                    return EffectResolution::Unresolved;
                }
                EffectResolution::Unrelated
            }
            Self::ForwardCall { call_span, .. } if recorded => EffectResolution::DirectSql {
                call_span: *call_span,
            },
            Self::DirectSql { call_span, .. } if origin_matches_slot(origin, slot) => {
                EffectResolution::DirectSql {
                    call_span: *call_span,
                }
            }
            Self::ForwardCall {
                callee: Some(callee),
                target_slot: ExecutorSlot::Positional(target_idx),
                passthrough_options: true,
                ..
            } if matches!(origin, ExecutorOrigin::Param(_) | ExecutorOrigin::Rest(..)) => {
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

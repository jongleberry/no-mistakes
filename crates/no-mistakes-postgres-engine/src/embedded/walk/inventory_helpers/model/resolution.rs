//! What an effect of a helper means for the executor that a call passes to it.

use super::super::model_slot::{origin_matches_slot, passes_on};
use super::{ExecutorOrigin, ExecutorSlot, HelperCallee, InventoryEffect};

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
    Unread,
}

impl InventoryEffect {
    /// Where the effect is reported. SQL that is read belongs to the call that runs
    /// it, and a gap to the copy that handed the executor on.
    pub fn place(&self, resolution: &EffectResolution<'_>) -> (u32, u32) {
        match self {
            Self::ForwardCall {
                call_span,
                gap: Some(gap),
                ..
            } => match resolution {
                EffectResolution::DirectSql { .. } => *call_span,
                _ => *gap,
            },
            Self::ForwardCall { call_span, .. }
            | Self::DirectSql { call_span, .. }
            | Self::Unresolved { call_span, .. }
            | Self::MemberRead { call_span, .. }
            | Self::UnreadUse { call_span, .. } => *call_span,
        }
    }

    pub fn resolve_for_slot(&self, slot: &ExecutorSlot, recorded: bool) -> EffectResolution<'_> {
        let origin = match self {
            Self::DirectSql { origin, .. }
            | Self::ForwardCall { origin, .. }
            | Self::Unresolved { origin, .. }
            | Self::MemberRead { origin, .. }
            | Self::UnreadUse { origin, .. } => origin,
        };
        if origin.param_index() != slot.arg_index() {
            return EffectResolution::Unrelated;
        }
        if let (ExecutorOrigin::Rest(_, excluded), Some(key)) = (origin, slot.property()) {
            if excluded.contains(key) {
                return EffectResolution::Unrelated;
            }
        }
        if let (
            ExecutorOrigin::ParamProp(_, prop)
            | ExecutorOrigin::ParamMember(_, prop)
            | ExecutorOrigin::ParamUnmodeled(_, Some(prop)),
            Some(slot_prop),
        ) = (origin, slot.property())
        {
            if prop != slot_prop {
                return EffectResolution::Unrelated;
            }
        }
        if let Self::UnreadUse { value, .. } = self {
            // `return query.id` reads a property of a positional executor.
            let property = matches!(
                (origin, slot),
                (ExecutorOrigin::ParamProp(_, prop), ExecutorSlot::Positional(_)) if prop != "query"
            );
            return if *value && property {
                EffectResolution::Unrelated
            } else {
                EffectResolution::Unread
            };
        }
        match self {
            Self::ForwardCall { call_span, .. } if recorded => EffectResolution::DirectSql {
                call_span: *call_span,
            },
            Self::MemberRead { .. } if matches!(slot, ExecutorSlot::OptionHolder(..)) => {
                EffectResolution::Unrelated
            }
            Self::DirectSql { call_span, .. } if origin_matches_slot(origin, slot) => {
                EffectResolution::DirectSql {
                    call_span: *call_span,
                }
            }
            Self::ForwardCall {
                callee: Some(callee),
                target_slot,
                passthrough_options: true,
                ..
            } if stays_whole(origin, slot) => match whole_object(origin, slot, target_slot) {
                Some(target_slot) => EffectResolution::ForwardCall {
                    callee,
                    target_slot,
                },
                None => EffectResolution::Unresolved,
            },
            Self::ForwardCall {
                callee: Some(callee),
                target_slot,
                ..
            } if passes_on(origin, slot, target_slot) => EffectResolution::ForwardCall {
                callee,
                target_slot: target_slot.clone(),
            },
            _ => EffectResolution::Unresolved,
        }
    }
}

/// Whether the value of `origin` keeps its own shape when it is passed on whole.
fn stays_whole(origin: &ExecutorOrigin, slot: &ExecutorSlot) -> bool {
    match origin {
        ExecutorOrigin::Param(_) | ExecutorOrigin::Rest(..) => true,
        ExecutorOrigin::ParamProp(..) => matches!(slot, ExecutorSlot::OptionHolder(..)),
        ExecutorOrigin::ParamMember(..) | ExecutorOrigin::ParamUnmodeled(..) => false,
    }
}

/// Where the executor arrives when `target` gets the whole object that holds it.
fn whole_object(
    origin: &ExecutorOrigin,
    slot: &ExecutorSlot,
    target: &ExecutorSlot,
) -> Option<ExecutorSlot> {
    let query = "query".to_owned();
    // `input.queryOptions` is an options object with a `query` of its own.
    let options = match (origin, slot) {
        (ExecutorOrigin::ParamProp(..), _) => ExecutorSlot::OptionProperty(0, query),
        _ => slot.clone(),
    };
    match (target, options) {
        (ExecutorSlot::Positional(arg), ExecutorSlot::Positional(_)) => {
            Some(ExecutorSlot::Positional(*arg))
        }
        (ExecutorSlot::OptionProperty(..), ExecutorSlot::Positional(_))
            if matches!(origin, ExecutorOrigin::Param(_)) =>
        {
            Some(target.clone())
        }
        (ExecutorSlot::Positional(arg), ExecutorSlot::OptionProperty(_, property)) => {
            Some(ExecutorSlot::OptionProperty(*arg, property))
        }
        (ExecutorSlot::Positional(arg), ExecutorSlot::OptionHolder(_, property)) => {
            Some(ExecutorSlot::OptionHolder(*arg, property))
        }
        (ExecutorSlot::OptionProperty(arg, key), ExecutorSlot::OptionProperty(_, property))
            if property == "query" =>
        {
            Some(ExecutorSlot::OptionHolder(*arg, key.clone()))
        }
        _ => None,
    }
}

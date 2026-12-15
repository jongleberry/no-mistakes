use super::options::{DelaySpec, Target};
use no_mistakes_ts_facts::module_facts::arguments::{
    ArgumentValue, ArgumentValues, InstancePropertyEvidence,
};
use serde_json::Value;

pub type AbsentSlot = (usize, Option<String>);
#[derive(Default)]
pub struct CallDelayArgs<'a> {
    pub values: Option<&'a ArgumentValues>,
    pub absent: Option<&'a [AbsentSlot]>,
    pub non_numeric: Option<&'a [AbsentSlot]>,
    pub incomplete: Option<&'a [AbsentSlot]>,
    pub instance: Option<&'a InstancePropertyEvidence>,
    pub call_derived_construct: bool,
    pub dynamic_scope: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DelayVerdict {
    Valid,
    Missing(String),
    Unanalyzable(String),
}

#[path = "judge_instance.rs"]
mod instance;

pub fn judge_arguments(args: &CallDelayArgs<'_>, target: &Target) -> DelayVerdict {
    match &target.delay {
        DelaySpec::Argument { index, property } => {
            judge_argument_delay(args, *index, property.as_deref())
        }
        DelaySpec::InstanceProperty(prop) => instance::judge_instance_property(args, prop),
    }
}

fn judge_argument_delay(
    args: &CallDelayArgs<'_>,
    pos: usize,
    property: Option<&str>,
) -> DelayVerdict {
    let Some(arguments) = args.values else {
        return DelayVerdict::Unanalyzable(
            "call arguments could not be statically analyzed".to_string(),
        );
    };
    if arguments.spread_from.is_some_and(|start| pos >= start) {
        return DelayVerdict::Unanalyzable(format!(
            "spread argument at or before argument {pos} hides whether a delay is supplied"
        ));
    }
    let Some(value) = arguments.values.get(pos) else {
        return DelayVerdict::Missing(match property {
            Some(prop) => format!("omits options argument {pos} with required `{prop}` delay"),
            None => format!("omits delay argument at position {pos}"),
        });
    };
    // A later pass running out of budget cannot undo a projected literal.
    let unknown = match (value, property) {
        (ArgumentValue::Object(map), Some(key)) => {
            matches!(map.get(key), Some(ArgumentValue::Unknown))
        }
        _ => matches!(value, ArgumentValue::Unknown),
    };
    if unknown && (has_slot(args.incomplete, pos, property) || has_slot(args.incomplete, pos, None))
    {
        return DelayVerdict::Unanalyzable(format!(
            "analysis limit reached while checking delay argument {pos}"
        ));
    }
    if has_slot(args.absent, pos, None) {
        return DelayVerdict::Missing(match property {
            Some(prop) => format!(
                "options argument {pos} is undefined instead of providing a positive `{prop}` delay"
            ),
            None => format!("delay argument {pos} is undefined or non-finite"),
        });
    }
    match property {
        None => judge_scalar_delay(value, args.non_numeric, pos),
        Some(prop) => judge_property_delay(value, args.absent, args.non_numeric, pos, prop),
    }
}

fn judge_scalar_delay(
    value: &ArgumentValue,
    non_numeric_slots: Option<&[AbsentSlot]>,
    pos: usize,
) -> DelayVerdict {
    if has_slot(non_numeric_slots, pos, None) {
        return DelayVerdict::Missing(format!("delay argument {pos} must be a positive duration"));
    }
    match value {
        ArgumentValue::Scalar(Value::Number(num))
            if num.as_f64().is_some_and(|n| n.is_finite() && n > 0.0) =>
        {
            DelayVerdict::Valid
        }
        ArgumentValue::Unknown => DelayVerdict::Valid,
        _ => DelayVerdict::Missing(format!("delay argument {pos} must be a positive duration")),
    }
}

fn judge_property_delay(
    value: &ArgumentValue,
    absent_slots: Option<&[AbsentSlot]>,
    non_numeric_slots: Option<&[AbsentSlot]>,
    pos: usize,
    prop: &str,
) -> DelayVerdict {
    match value {
        ArgumentValue::Object(map) => {
            let Some(prop_value) = map.get(prop) else {
                return DelayVerdict::Missing(format!(
                    "options argument {pos} omits required `{prop}` delay"
                ));
            };
            if has_slot(absent_slots, pos, Some(prop)) {
                return DelayVerdict::Missing(format!(
                    "options property `{prop}` is undefined or non-finite"
                ));
            }
            if has_slot(non_numeric_slots, pos, Some(prop)) {
                return DelayVerdict::Missing(format!(
                    "options property `{prop}` must be a positive duration"
                ));
            }
            match prop_value {
                ArgumentValue::Scalar(Value::Number(num))
                    if num.as_f64().is_some_and(|n| n.is_finite() && n > 0.0) =>
                {
                    DelayVerdict::Valid
                }
                ArgumentValue::Unknown => DelayVerdict::Valid,
                _ => DelayVerdict::Missing(format!(
                    "options property `{prop}` must be a positive duration"
                )),
            }
        }
        ArgumentValue::Unknown => DelayVerdict::Unanalyzable(format!(
            "options argument {pos} is not a closed object literal, so `{prop}` could not be verified"
        )),
        _ => DelayVerdict::Missing(format!(
            "options argument {pos} must be an object supplying a positive `{prop}` delay"
        )),
    }
}

fn has_slot(absent_slots: Option<&[AbsentSlot]>, pos: usize, prop: Option<&str>) -> bool {
    absent_slots.is_some_and(|slots| {
        slots
            .iter()
            .any(|(index, key)| *index == pos && key.as_deref() == prop)
    })
}

#[cfg(test)]
mod tests;

use super::{SuiteOptions, Value};

pub(super) fn linked(
    argument: &SuiteOptions,
    lookup: &impl Fn(&str) -> Option<Value>,
) -> SuiteOptions {
    match argument {
        SuiteOptions::Awaited(value) => match linked(value, lookup) {
            SuiteOptions::Promise(result) => *result,
            other => other,
        },
        SuiteOptions::Imported(name) => match lookup(name) {
            Some(Value::Other | Value::Function(_)) => SuiteOptions::Inherit,
            Some(Value::Object(object)) => object.options,
            Some(Value::Override) => SuiteOptions::Replace,
            _ => SuiteOptions::Unknown,
        },
        SuiteOptions::Factory(name) => match lookup(name) {
            Some(Value::Function(options)) => options,
            _ => SuiteOptions::Unknown,
        },
        SuiteOptions::Fallback(..) | SuiteOptions::Combined { .. } => {
            outcomes(argument, lookup).finish()
        }
        options => options.clone(),
    }
}

mod outcomes;
use outcomes::Outcomes;

fn outcomes(argument: &SuiteOptions, lookup: &impl Fn(&str) -> Option<Value>) -> Outcomes {
    match argument {
        SuiteOptions::Combined { parts, conditional } => {
            let mut result = Outcomes::default();
            for part in parts {
                let next = outcomes(part, lookup);
                if *conditional {
                    result.choose(next);
                } else {
                    result.spread(next);
                }
            }
            result
        }
        SuiteOptions::Fallback(left, right, or) => {
            let mut result = outcomes(left, lookup);
            if result.take_fallback(*or) {
                result.choose(outcomes(right, lookup));
            }
            result
        }
        _ => Outcomes::from(linked(argument, lookup)),
    }
}

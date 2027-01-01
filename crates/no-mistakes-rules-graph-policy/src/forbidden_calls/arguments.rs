use super::config::{ArgumentConditions, ArgumentPredicate, Condition, Literal};
pub(crate) use no_mistakes_core::codebase::rules::call_policy::call_argument_values as for_call;
use no_mistakes_core::codebase::ts_source::module_facts::arguments::{
    ArgumentValue, ArgumentValues,
};

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Match {
    Yes,
    No,
    Unknown,
}

pub(super) fn matches(
    conditions: &ArgumentConditions,
    arguments: Option<&ArgumentValues>,
) -> Match {
    let Some(arguments) = arguments else {
        return Match::Unknown;
    };
    let mut unknown = false;
    for predicate in &conditions.all {
        match one(predicate, arguments) {
            Match::No => return Match::No,
            Match::Unknown => unknown = true,
            Match::Yes => {}
        }
    }
    if unknown {
        Match::Unknown
    } else {
        Match::Yes
    }
}

fn one(predicate: &ArgumentPredicate, arguments: &ArgumentValues) -> Match {
    if arguments
        .spread_from
        .is_some_and(|start| predicate.position >= start)
    {
        return Match::Unknown;
    }
    let Some(mut value) = arguments.values.get(predicate.position) else {
        return Match::No;
    };
    if let Some(property) = &predicate.property {
        match value {
            ArgumentValue::Object(values) => {
                let Some(selected) = values.get(property) else {
                    return Match::No;
                };
                value = selected;
            }
            ArgumentValue::Unknown => return Match::Unknown,
            _ => return Match::No,
        }
    }
    match &predicate.condition {
        Condition::Equals(expected) => literal(expected, value),
        Condition::Includes(expected) => includes(expected, value),
        Condition::Excludes(expected) => match includes(expected, value) {
            Match::Yes => Match::No,
            Match::No if matches!(value, ArgumentValue::Array(_)) => Match::Yes,
            result => result,
        },
    }
}

fn literal(expected: &Literal, value: &ArgumentValue) -> Match {
    let actual = match value {
        ArgumentValue::Unknown => return Match::Unknown,
        ArgumentValue::Scalar(actual) => actual,
        _ => return Match::No,
    };
    let equal = match expected {
        Literal::String(value) => actual.as_str() == Some(value),
        Literal::Boolean(value) => actual.as_bool() == Some(*value),
        Literal::Number(value) => actual.as_f64() == Some(*value),
        Literal::Null(()) => actual.is_null(),
    };
    if equal {
        Match::Yes
    } else {
        Match::No
    }
}

fn includes(expected: &Literal, value: &ArgumentValue) -> Match {
    let values = match value {
        ArgumentValue::Array(values) => values,
        ArgumentValue::Unknown => return Match::Unknown,
        _ => return Match::No,
    };
    let mut unknown = false;
    for value in values {
        match literal(expected, value) {
            Match::Yes => return Match::Yes,
            Match::Unknown => unknown = true,
            Match::No => {}
        }
    }
    if unknown {
        Match::Unknown
    } else {
        Match::No
    }
}

#[cfg(test)]
#[path = "argument_match_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "argument_confidence_tests.rs"]
mod confidence_tests;
